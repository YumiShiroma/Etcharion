//! The D-code anchors of one view, kept until the view changes.
//!
//! The labels are stroke segments in the board pass, and the pass rebuilds and
//! uploads their buffer whenever the anchor set changes. The set was queried
//! from the exact viewport on every frame, so every pan frame changed it and
//! re-uploaded 0.6–2 MB; the query and its sort cost 16.2 ms in debug on 2 000
//! anchors.
//!
//! The anchors are now queried for the viewport grown by a quarter of its size
//! and snapped outward to that same cell. A pan inside one cell asks the index
//! nothing and uploads nothing, a label that is on screen keeps its place
//! because its neighbours are in the query either way, and the anchors outside
//! the viewport are simply clipped by the pass. What the cache names, and so
//! what invalidates it:
//!
//! - **a board edit** — the identity and the revision, because the flashes it
//!   labels are layer objects;
//! - **a layer toggle** — the visible flags, because a hidden layer's D-codes
//!   are not labelled;
//! - **a hidden drill tool** — a fingerprint of the dock's hidden codes;
//! - **a zoom** — the camera scale, because the glyph box and the spacing test
//!   are both in world millimetres scaled by it;
//! - **a pan across a cell** — the snapped box, which is the only part of the
//!   camera the key carries.
//!
//! A pan therefore invalidates once per cell rather than once per frame, and a
//! render-only repaint invalidates nothing.

use std::sync::Arc;

use etcharion_model::{Board, LayerKind, Nm, ObjectKind, Point};
use etcharion_render::{Hit, LabelAnchor, layer_colour};

use crate::shared::SharedBoard;

/// How much of the viewport the anchor box grows on each side, as a fraction.
///
/// The growth is what keeps a label on screen from losing the neighbour that
/// decides whether it is placed, and it is also the cell the box is snapped to:
/// a pan smaller than this asks nothing.
const GROW: f32 = 0.25;

/// The smallest growth of the box, in points, for a very small canvas.
const GROW_MIN: f32 = 24.0;

/// How large a label is on this screen.
#[derive(Clone, Copy, Debug)]
pub(crate) struct LabelSize {
    /// Camera scale, pixels per millimetre.
    pub(crate) pixels_per_mm: f32,
    /// Interface scale, pixels per point.
    pub(crate) pixels_per_point: f32,
}

/// The D-code anchors inside a world box, one per pad, in a stable order.
///
/// A mask opening, a paste pad and the copper pad under them sit on the same
/// centre with three different D-codes. The active layer wins the position so a
/// technician working on paste reads paste codes rather than the copper code
/// hidden under them; copper wins next, and the rest of the tie-break keeps the
/// result stable from frame to frame. Two labels closer than a glyph box read as
/// one smear, so a spot takes one label and its neighbours give way — the
/// threshold is in world millimetres, which is a screen distance scaled by the
/// zoom.
pub(crate) fn collect_anchors(
    board: &etcharion_model::Board,
    index: &etcharion_render::PickIndex,
    visible: &[bool],
    hidden: &std::collections::BTreeMap<String, std::collections::BTreeSet<u32>>,
    active_layer: Option<usize>,
    bounds: (Point, Point),
    size: LabelSize,
) -> Vec<LabelAnchor> {
    let scale = size.pixels_per_mm.max(0.000_1);
    let pixels_per_point = size.pixels_per_point;
    let mut hits = index.query(
        board,
        bounds.0,
        bounds.1,
        visible,
        Some(ObjectKind::Flash),
        // No cap here: the spacing rule below is what bounds the buffer, and a
        // cap inside the tree walk dropped whichever pads the index reached
        // last, so a corner of the view lost its labels at some zooms.
        usize::MAX,
    );
    hits.sort_by(|left, right| {
        label_rank(board, left, active_layer)
            .cmp(&label_rank(board, right, active_layer))
            .then_with(|| label_size(board, right).cmp(&label_size(board, left)))
            .then_with(|| {
                board.layers[left.layer].objects[left.object]
                    .aperture
                    .cmp(&board.layers[right.layer].objects[right.object].aperture)
            })
    });
    // One label per patch of screen wide enough for the text itself: a row of
    // pads with the same four-digit D-code otherwise printed a solid band of
    // overlapping glyphs. The gap is the label's fitted world box plus a small
    // margin, so shrinking a label to its pad also lets tighter neighbours show.
    let mut spread = Spread::new(8.0 / scale);
    // D-code numbers are local to each layer: D15 on top copper and D15 on
    // bottom copper are both labelled at their own pads. A mask opening and the
    // copper pad under it are separated by the spread check below, with the
    // active layer winning the shared centre by the sort above.
    let mut anchors = Vec::with_capacity(hits.len());
    for hit in hits {
        let Some(layer) = board.layers.get(hit.layer) else {
            continue;
        };
        let Some(object) = layer.objects.get(hit.object) else {
            continue;
        };
        if hidden
            .get(&layer.name)
            .is_some_and(|codes| codes.contains(&object.aperture))
        {
            continue;
        }
        let Some(centre) = layer.object_points(object).first() else {
            continue;
        };
        // A pad buried under a higher visible copper layer has no label: the
        // bottom D-code must not float over the top copper that covers it.
        // Mask, paste and silkscreen openings stay overlays of their copper
        // pad, and drill discs are holes rather than occluders.
        if index.covered_above(
            board,
            *centre,
            visible,
            hit.layer,
            layer.kind() == LayerKind::Copper,
        ) {
            continue;
        }
        let world = [
            centre.x.get() as f32 / 1_000_000.0,
            centre.y.get() as f32 / 1_000_000.0,
        ];
        let extent =
            layer
                .flash_bounds(object.aperture)
                .map_or([f32::INFINITY; 2], |(min, max)| {
                    [
                        (max.x.get().saturating_sub(min.x.get())) as f32 / 1e6,
                        (max.y.get().saturating_sub(min.y.get())) as f32 / 1e6,
                    ]
                });
        let [label_width, label_height] =
            etcharion_render::label_world_box(object.aperture, extent, scale, pixels_per_point);
        let near = (label_width + 2.0 / scale, label_height * 13.0 / 11.0);
        if !spread.take(world, near) {
            continue;
        }
        let [r, g, b, _] = layer_colour(layer.kind(), layer.side);
        anchors.push(LabelAnchor {
            position: world,
            code: object.aperture,
            colour: [r, g, b, 1.0],
            extent,
        });
    }
    anchors
}

/// The layer priority of a flash in the label overlay.
///
/// The active layer comes first, then copper, then the render rank; the last
/// two tie-breaks are applied in [`collect_anchors`].
fn label_rank(board: &Board, hit: &Hit, active_layer: Option<usize>) -> (bool, bool, u16) {
    let layer = &board.layers[hit.layer];
    (
        Some(hit.layer) != active_layer,
        layer.kind() != LayerKind::Copper,
        layer.ty.render_rank(),
    )
}

/// The larger dimension of a flash's aperture, in nanometres.
///
/// A large pad with a via in it takes the label spot before the small via, so
/// the via's D-code does not cover the pad's own D-code label.
fn label_size(board: &Board, hit: &Hit) -> i64 {
    let layer = &board.layers[hit.layer];
    layer
        .flash_bounds(layer.objects[hit.object].aperture)
        .map_or(0, |(min, max)| {
            (max.x.get() - min.x.get()).max(max.y.get() - min.y.get())
        })
}

/// One label per screen cell, checked in a grid rather than a list.
///
/// Two labels closer than `near` overlap, so the second one is dropped. A list
/// of every placed position made that check quadratic, which is why a cap used
/// to cut the view short; the grid keeps it linear and lets the whole viewport
/// through, so no corner loses its labels at a zoom.
struct Spread {
    /// Side of one grid cell, in millimetres.
    cell: f32,
    cells: std::collections::HashMap<(i64, i64), Vec<[f32; 2]>>,
}

impl Spread {
    fn new(cell: f32) -> Self {
        Self {
            cell: cell.max(0.000_1),
            cells: std::collections::HashMap::new(),
        }
    }

    /// Takes `world` when no label within its own `near` already sits there.
    ///
    /// `near` is the label's own box, not a constant: a four-digit code is
    /// wider than a one-digit code, and both must be readable.
    fn take(&mut self, world: [f32; 2], near: (f32, f32)) -> bool {
        let cell = (
            (world[0] / self.cell).floor() as i64,
            (world[1] / self.cell).floor() as i64,
        );
        let reach_x = (near.0 / self.cell).ceil() as i64;
        let reach_y = (near.1 / self.cell).ceil() as i64;
        for across in -reach_x..=reach_x {
            for down in -reach_y..=reach_y {
                if let Some(points) = self.cells.get(&(cell.0 + across, cell.1 + down))
                    && points.iter().any(|other| {
                        (other[0] - world[0]).abs() < near.0 && (other[1] - world[1]).abs() < near.1
                    })
                {
                    return false;
                }
            }
        }
        self.cells.entry(cell).or_default().push(world);
        true
    }
}

/// A fingerprint of the drill dock's hidden tools, which the labels follow.
pub(crate) fn drill_hidden_key(
    hidden: &std::collections::BTreeMap<String, std::collections::BTreeSet<u32>>,
) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    for (layer, codes) in hidden {
        layer.hash(&mut hasher);
        for code in codes {
            code.hash(&mut hasher);
        }
    }
    hasher.finish()
}

/// What an anchor set describes.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Key {
    identity: usize,
    revision: u64,
    visible: Vec<bool>,
    /// Fingerprint of the drill dock's hidden tools.
    hidden: u64,
    /// Layer whose codes own their positions first.
    active: Option<usize>,
    /// The camera scale, as bits, because the glyph box depends on it.
    scale: u32,
    /// The snapped query box, in nanometres.
    min: (i64, i64),
    max: (i64, i64),
}

/// The anchors of one view, and the fingerprint the label buffer keys on.
#[derive(Default)]
pub(crate) struct LabelCache {
    key: Option<Key>,
    anchors: Arc<Vec<LabelAnchor>>,
    /// Fingerprint of the anchor set alone, without the camera.
    set: u64,
    /// How many times the index was asked; a test reads it.
    pub(crate) builds: usize,
}

impl LabelCache {
    /// The anchors for this view, querying only when the view moved on.
    ///
    /// `build` receives the two corners of the box to query, in nanometres, and
    /// returns the anchors in it. It runs at most once per cell of the pan and
    /// once per zoom, layer toggle, hidden-tool change or board edit.
    pub(crate) fn anchors(
        &mut self,
        board: &SharedBoard,
        visible: &[bool],
        focus: (u64, Option<usize>),
        camera: etcharion_render::Camera,
        viewport: [f32; 2],
        build: impl FnOnce(Point, Point) -> Vec<LabelAnchor>,
    ) -> (Arc<Vec<LabelAnchor>>, u64) {
        let (min, max) = anchor_box(camera.centre, camera.scale, viewport);
        let key = Key {
            identity: board.identity(),
            revision: board.revision(),
            visible: visible.to_vec(),
            hidden: focus.0,
            active: focus.1,
            scale: camera.scale.to_bits(),
            min: (min.x.get(), min.y.get()),
            max: (max.x.get(), max.y.get()),
        };
        if self.key.as_ref() != Some(&key) {
            let anchors = build(min, max);
            self.set = etcharion_render::anchor_set_key(&anchors);
            self.anchors = Arc::new(anchors);
            self.key = Some(key);
            self.builds += 1;
        }
        (Arc::clone(&self.anchors), self.set)
    }

    /// Forgets everything, so the next frame queries again.
    pub(crate) fn clear(&mut self) {
        self.key = None;
    }
}

/// The world box the anchors are queried for, in nanometres.
///
/// The viewport is grown by [`GROW`] of its size and the result is snapped
/// outward to that growth, so a pan inside one cell queries the same box.
fn anchor_box(centre: [f32; 2], scale: f32, viewport: [f32; 2]) -> (Point, Point) {
    let scale = scale.max(0.000_1);
    let half = [viewport[0] * 0.5 / scale, viewport[1] * 0.5 / scale];
    let grow = [
        (viewport[0] * GROW).max(GROW_MIN) / scale,
        (viewport[1] * GROW).max(GROW_MIN) / scale,
    ];
    let low = [centre[0] - half[0] - grow[0], centre[1] - half[1] - grow[1]];
    let high = [centre[0] + half[0] + grow[0], centre[1] + half[1] + grow[1]];
    let min = [
        (low[0] / grow[0]).floor() * grow[0],
        (low[1] / grow[1]).floor() * grow[1],
    ];
    let max = [
        (high[0] / grow[0]).ceil() * grow[0],
        (high[1] / grow[1]).ceil() * grow[1],
    ];
    (nm_point(min), nm_point(max))
}

/// A world point in millimetres as a model point.
fn nm_point(world: [f32; 2]) -> Point {
    Point::new(
        Nm::new((f64::from(world[0]) * 1_000_000.0) as i64),
        Nm::new((f64::from(world[1]) * 1_000_000.0) as i64),
    )
}

/// Whether a viewport covers a world point, for the test's own assertion.
#[cfg(test)]
fn covers(min: Point, max: Point, world: [f32; 2]) -> bool {
    let at = nm_point(world);
    at.x >= min.x && at.x <= max.x && at.y >= min.y && at.y <= max.y
}

/// The labels are drawn in the board pass, which is why the key ignores the
/// camera's centre: a pan that keeps the anchors must not upload them again.
#[cfg(test)]
mod tests {
    use super::*;
    use etcharion_model::{Board, Layer, LayerKind, LayerSide};

    fn board() -> SharedBoard {
        let mut board = Board::new();
        board.push(Layer::new("F.Cu", LayerKind::Copper, LayerSide::Top));
        SharedBoard::new(board)
    }

    /// Viewport of 1280 × 720 at a scale where a millimetre is 40 points.
    const VIEW: [f32; 2] = [1280.0, 720.0];
    const SCALE: f32 = 40.0;

    /// A camera looking at `centre` at `scale` points per millimetre.
    fn cam(centre: [f32; 2], scale: f32) -> etcharion_render::Camera {
        etcharion_render::Camera { centre, scale }
    }

    fn anchor(at: f32) -> LabelAnchor {
        LabelAnchor {
            extent: [f32::INFINITY; 2],
            position: [at, 0.0],
            code: 10,
            colour: [1.0, 1.0, 1.0, 1.0],
        }
    }

    #[test]
    fn a_dense_field_loses_no_label_to_a_cap() {
        // Three thousand pads a millimetre apart at this spacing do not
        // overlap. The view used to stop after two thousand of them, which left
        // a corner of the board bare at some zooms.
        let near = (0.45, 0.25);
        let mut spread = Spread::new(0.1);
        let mut taken = 0;
        for row in 0..50 {
            for column in 0..60 {
                if spread.take([column as f32, row as f32], near) {
                    taken += 1;
                }
            }
        }
        assert_eq!(taken, 3_000);
    }

    #[test]
    fn a_label_too_close_to_its_neighbour_is_dropped() {
        let near = (0.45, 0.25);
        let mut spread = Spread::new(0.1);
        assert!(spread.take([0.0, 0.0], near));
        assert!(!spread.take([0.0, 0.0], near), "the same pad twice");
        assert!(!spread.take([0.2, 0.0], near), "inside the horizontal gap");
        assert!(!spread.take([0.0, 0.1], near), "inside the vertical gap");
        assert!(spread.take([0.5, 0.0], near), "past the gap");
    }

    #[test]
    fn a_wider_code_needs_a_wider_gap() {
        // A four-digit D-code is four glyphs wider than a one-digit one, so a
        // neighbour that fits beside `D1` does not fit beside `D1234`.
        let mut short = Spread::new(0.1);
        assert!(short.take([0.0, 0.0], (0.25, 0.2)));
        assert!(short.take([0.3, 0.0], (0.25, 0.2)));

        let mut long = Spread::new(0.1);
        assert!(long.take([0.0, 0.0], (1.1, 0.2)));
        assert!(
            !long.take([0.3, 0.0], (1.1, 0.2)),
            "the long code would overlap"
        );
        assert!(long.take([1.3, 0.0], (1.1, 0.2)));
    }

    #[test]
    fn a_pan_inside_a_cell_asks_the_index_nothing() {
        let board = board();
        let visible = [true];
        let mut cache = LabelCache::default();
        let mut built = 0;
        // A cell is 1280 / 4 points wide, which is 8 mm at this zoom; the pan
        // starts in the middle of one so it has 4 mm of room on each side.
        for step in 0..8 {
            let centre = [4.0 + step as f32 * 0.1, 4.0];
            cache.anchors(
                &board,
                &visible,
                (0, None),
                cam(centre, SCALE),
                VIEW,
                |_, _| {
                    built += 1;
                    vec![anchor(1.0)]
                },
            );
        }
        assert_eq!(cache.builds, 1, "one query for a pan inside one cell");
        assert_eq!(built, 1);
    }

    #[test]
    fn a_pan_across_a_cell_queries_again() {
        let board = board();
        let visible = [true];
        let mut cache = LabelCache::default();
        cache.anchors(
            &board,
            &visible,
            (0, None),
            cam([0.0, 0.0], SCALE),
            VIEW,
            |_, _| vec![anchor(0.0)],
        );
        // A cell is 1280 × 0.25 / 40 = 8 mm; 20 mm is more than two of them.
        cache.anchors(
            &board,
            &visible,
            (0, None),
            cam([20.0, 0.0], SCALE),
            VIEW,
            |_, _| vec![anchor(20.0)],
        );
        assert_eq!(cache.builds, 2, "a pan across the field is a new view");
    }

    #[test]
    fn the_anchors_cover_the_viewport_and_the_labels_beside_it() {
        let board = board();
        let visible = [true];
        let mut cache = LabelCache::default();
        let (min, max) = anchor_box([0.0, 0.0], SCALE, VIEW);
        // Half a viewport is 16 mm wide and 9 mm tall; the box grows past it.
        assert!(covers(min, max, [15.9, 8.9]), "the corner of the view");
        assert!(covers(min, max, [16.0 + 7.9, 0.0]), "a label past the edge");
        assert!(covers(min, max, [-7.9, -8.0]), "and on the other side");
        cache.anchors(
            &board,
            &visible,
            (0, None),
            cam([0.0, 0.0], SCALE),
            VIEW,
            |_, _| Vec::new(),
        );
    }

    #[test]
    fn a_zoom_a_layer_toggle_a_hidden_tool_and_an_edit_all_invalidate() {
        let mut board = board();
        let visible = [true];
        let mut cache = LabelCache::default();
        let view =
            |cache: &mut LabelCache, board: &SharedBoard, visible: &[bool], scale, hidden| {
                cache.anchors(
                    board,
                    visible,
                    (hidden, None),
                    cam([0.0, 0.0], scale),
                    VIEW,
                    |_, _| vec![anchor(0.0)],
                );
            };
        view(&mut cache, &board, &visible, SCALE, 0);
        assert_eq!(cache.builds, 1);
        // A repaint of the same view asks nothing, however many times.
        view(&mut cache, &board, &visible, SCALE, 0);
        view(&mut cache, &board, &visible, SCALE, 0);
        assert_eq!(cache.builds, 1, "no change, no query");

        view(&mut cache, &board, &visible, SCALE * 2.0, 0);
        assert_eq!(cache.builds, 2, "a zoom re-queries, the glyph box moved");
        view(&mut cache, &board, &visible, SCALE * 2.0, 0);
        assert_eq!(cache.builds, 2);

        view(&mut cache, &board, &[false], SCALE * 2.0, 0);
        assert_eq!(cache.builds, 3, "a hidden layer labels other flashes");
        view(&mut cache, &board, &[false], SCALE * 2.0, 7);
        assert_eq!(cache.builds, 4, "a hidden drill tool removes its labels");

        board.layers.clear();
        view(&mut cache, &board, &[false], SCALE * 2.0, 7);
        assert_eq!(cache.builds, 5, "an edit changes the flashes");
    }

    #[test]
    fn the_active_layer_wins_the_label_at_a_stacked_pad() {
        use etcharion_model::{Aperture, ApertureShape, ObjectKind};
        let mut copper = Layer::new("F.Cu", LayerKind::Copper, LayerSide::Top);
        copper.apertures.insert(
            26,
            Aperture {
                code: 26,
                shape: ApertureShape::Circle {
                    diameter: Nm::new(400_000),
                },
            },
        );
        copper.add_object(ObjectKind::Flash, 26, Nm::ZERO, &[Point::ORIGIN], &[]);
        let mut paste = Layer::new("F.Paste", LayerKind::Paste, LayerSide::Top);
        paste.apertures.insert(
            30,
            Aperture {
                code: 30,
                shape: ApertureShape::Circle {
                    diameter: Nm::new(300_000),
                },
            },
        );
        paste.add_object(ObjectKind::Flash, 30, Nm::ZERO, &[Point::ORIGIN], &[]);
        let mut board = Board::new();
        board.push(copper);
        board.push(paste);
        etcharion_model::order_for_render(&mut board);
        let index = etcharion_render::PickIndex::build(&board);
        let visible = [true, true];
        let hidden = std::collections::BTreeMap::new();
        let labels_at = |active_layer| {
            collect_anchors(
                &board,
                &index,
                &visible,
                &hidden,
                active_layer,
                (
                    Point::new(Nm::new(-1_000_000), Nm::new(-1_000_000)),
                    Point::new(Nm::new(1_000_000), Nm::new(1_000_000)),
                ),
                LabelSize {
                    pixels_per_mm: SCALE,
                    pixels_per_point: 1.0,
                },
            )
            .iter()
            .map(|anchor| anchor.code)
            .collect::<Vec<_>>()
        };
        assert_eq!(labels_at(None), vec![26], "copper wins by default");
        assert_eq!(labels_at(Some(0)), vec![30], "the active paste layer wins");
        assert_eq!(labels_at(Some(1)), vec![26], "the active copper layer wins");
    }

    #[test]
    fn a_lower_pad_hidden_by_higher_copper_loses_its_label() {
        use etcharion_model::{Aperture, ApertureShape, ObjectKind};
        let pad = |name: &str| {
            let mut layer = Layer::new(name, LayerKind::Copper, LayerSide::Top);
            layer.apertures.insert(
                10,
                Aperture {
                    code: 10,
                    shape: ApertureShape::Circle {
                        diameter: Nm::new(400_000),
                    },
                },
            );
            layer
        };
        let mut top = pad("F.Cu");
        top.add_object(ObjectKind::Flash, 10, Nm::ZERO, &[Point::ORIGIN], &[]);
        let mut bottom = pad("B.Cu");
        bottom.add_object(ObjectKind::Flash, 12, Nm::ZERO, &[Point::ORIGIN], &[]);
        bottom.add_object(
            ObjectKind::Flash,
            12,
            Nm::ZERO,
            &[Point::new(Nm::new(5_000_000), Nm::ZERO)],
            &[],
        );
        bottom.apertures.insert(
            12,
            Aperture {
                code: 12,
                shape: ApertureShape::Circle {
                    diameter: Nm::new(400_000),
                },
            },
        );
        let mut board = Board::new();
        board.push(top);
        board.push(bottom);
        let index = etcharion_render::PickIndex::build(&board);
        let bounds = (
            Point::new(Nm::new(-1_000_000), Nm::new(-1_000_000)),
            Point::new(Nm::new(6_000_000), Nm::new(1_000_000)),
        );
        let labels_at = |visible: [bool; 2], active_layer| {
            collect_anchors(
                &board,
                &index,
                &visible,
                &std::collections::BTreeMap::new(),
                active_layer,
                bounds,
                LabelSize {
                    pixels_per_mm: SCALE,
                    pixels_per_point: 1.0,
                },
            )
            .iter()
            .map(|anchor| (anchor.code, anchor.position[0]))
            .collect::<Vec<_>>()
        };
        let both = labels_at([true, true], Some(1));
        assert!(
            both.iter().any(|(code, x)| *code == 10 && x.abs() < 1e-4),
            "the top pad keeps its label: {both:?}"
        );
        assert!(
            both.iter()
                .any(|(code, x)| *code == 12 && (x - 5.0).abs() < 1e-4),
            "the exposed bottom pad keeps its label: {both:?}"
        );
        assert!(
            !both.iter().any(|(code, x)| *code == 12 && x.abs() < 1e-4),
            "the bottom pad under the top pad is hidden: {both:?}"
        );
        let hidden_top = labels_at([false, true], Some(1));
        assert!(
            hidden_top
                .iter()
                .any(|(code, x)| *code == 12 && x.abs() < 1e-4),
            "hiding the top layer reveals the bottom label: {hidden_top:?}"
        );
    }

    #[test]
    fn the_same_d_code_on_two_layers_labels_both_positions() {
        use etcharion_model::{Aperture, ApertureShape, ObjectKind};
        let pad = || {
            let mut layer = Layer::new("Cu", LayerKind::Copper, LayerSide::Top);
            layer.apertures.insert(
                15,
                Aperture {
                    code: 15,
                    shape: ApertureShape::Circle {
                        diameter: Nm::new(400_000),
                    },
                },
            );
            layer
        };
        let mut top = pad();
        top.add_object(ObjectKind::Flash, 15, Nm::ZERO, &[Point::ORIGIN], &[]);
        let mut bottom = pad();
        bottom.add_object(
            ObjectKind::Flash,
            15,
            Nm::ZERO,
            &[Point::new(Nm::new(5_000_000), Nm::ZERO)],
            &[],
        );
        let mut board = Board::new();
        board.push(top);
        board.push(bottom);
        let index = etcharion_render::PickIndex::build(&board);
        let anchors = collect_anchors(
            &board,
            &index,
            &[true, true],
            &std::collections::BTreeMap::new(),
            Some(1),
            (
                Point::new(Nm::new(-1_000_000), Nm::new(-1_000_000)),
                Point::new(Nm::new(6_000_000), Nm::new(1_000_000)),
            ),
            LabelSize {
                pixels_per_mm: SCALE,
                pixels_per_point: 1.0,
            },
        );
        assert_eq!(anchors.len(), 2, "both layers keep their D15 label");
        let mut xs = anchors
            .iter()
            .map(|anchor| anchor.position[0])
            .collect::<Vec<_>>();
        xs.sort_by(f32::total_cmp);
        assert!((xs[0] - 0.0).abs() < 1e-4);
        assert!((xs[1] - 5.0).abs() < 1e-4);
    }

    #[test]
    fn a_large_pad_keeps_its_label_over_a_smaller_via_inside_it() {
        use etcharion_model::{Aperture, ApertureShape, ObjectKind};
        let mut layer = Layer::new("F.Cu", LayerKind::Copper, LayerSide::Top);
        layer.apertures.insert(
            17,
            Aperture {
                code: 17,
                shape: ApertureShape::Circle {
                    diameter: Nm::new(450_000),
                },
            },
        );
        layer.apertures.insert(
            186,
            Aperture {
                code: 186,
                shape: ApertureShape::Rectangle {
                    width: Nm::new(2_400_000),
                    height: Nm::new(2_200_000),
                    rotation: etcharion_model::Deg::new(0.0),
                    corner: etcharion_model::CornerStyle::Square,
                    mirror: etcharion_model::Mirror::None,
                    corner_size: Nm::ZERO,
                },
            },
        );
        layer.add_object(ObjectKind::Flash, 17, Nm::ZERO, &[Point::ORIGIN], &[]);
        layer.add_object(ObjectKind::Flash, 186, Nm::ZERO, &[Point::ORIGIN], &[]);
        let mut board = Board::new();
        board.push(layer);
        let index = etcharion_render::PickIndex::build(&board);
        let anchors = collect_anchors(
            &board,
            &index,
            &[true],
            &std::collections::BTreeMap::new(),
            Some(0),
            (
                Point::new(Nm::new(-2_000_000), Nm::new(-2_000_000)),
                Point::new(Nm::new(2_000_000), Nm::new(2_000_000)),
            ),
            LabelSize {
                pixels_per_mm: SCALE,
                pixels_per_point: 1.0,
            },
        );
        assert_eq!(
            anchors.iter().map(|anchor| anchor.code).collect::<Vec<_>>(),
            vec![186]
        );
    }

    /// A dense pad field: one copper flash every half millimetre.
    fn pad_field() -> (SharedBoard, etcharion_render::PickIndex) {
        use etcharion_model::{Aperture, ApertureShape, ObjectKind};
        let mut layer = Layer::new("F.Cu", LayerKind::Copper, LayerSide::Top);
        layer.apertures.insert(
            10,
            Aperture {
                code: 10,
                shape: ApertureShape::Circle {
                    diameter: Nm::new(300_000),
                },
            },
        );
        for row in 0..80 {
            for column in 0..160 {
                layer.add_object(
                    ObjectKind::Flash,
                    10,
                    Nm::ZERO,
                    &[Point::new(
                        Nm::new(column * 500_000),
                        Nm::new(row * 500_000),
                    )],
                    &[],
                );
            }
        }
        let mut board = Board::new();
        board.push(layer);
        let shared = SharedBoard::new(board);
        let index = etcharion_render::PickIndex::build(&shared);
        (shared, index)
    }

    /// The measurement behind `docs/metrics-log.md` 0.0.835.
    ///
    /// Twenty frames of a slow pan at label zoom, one query per frame against
    /// one query per cell. The bytes are the label buffer a frame would upload,
    /// counted as segments of 32 bytes, which is the size of one instance.
    #[test]
    #[ignore]
    fn a_pan_measures_the_per_frame_query_against_the_cache() {
        use std::sync::atomic::AtomicUsize;
        let (board, index) = pad_field();
        let visible = [true];
        let hidden = std::collections::BTreeMap::new();
        let camera = |step: usize| [4.0 + step as f32 * 0.05, 4.0];

        let frames = 20;
        let uploaded = AtomicUsize::new(0);
        let mut before = Vec::new();
        for step in 0..frames {
            let start = std::time::Instant::now();
            let (min, max) = anchor_box(camera(step), SCALE, VIEW);
            let anchors = collect_anchors(
                &board,
                &index,
                &visible,
                &hidden,
                None,
                (min, max),
                LabelSize {
                    pixels_per_mm: SCALE,
                    pixels_per_point: 1.0,
                },
            );
            let segments = etcharion_render::label_segments(
                &anchors,
                etcharion_render::Camera {
                    centre: camera(step),
                    scale: SCALE,
                },
                1.0,
            );
            uploaded.fetch_add(segments.len(), std::sync::atomic::Ordering::Relaxed);
            std::hint::black_box(etcharion_render::anchor_set_key(&anchors));
            before.push(start.elapsed().as_secs_f64() * 1e3);
        }
        before.sort_by(f64::total_cmp);

        let mut cache = LabelCache::default();
        let mut after = Vec::new();
        let mut cached_upload = 0usize;
        let mut last = 0u64;
        let mut found = 0usize;
        for step in 0..frames {
            let start = std::time::Instant::now();
            let (anchors, set) = cache.anchors(
                &board,
                &visible,
                (drill_hidden_key(&hidden), None),
                cam(camera(step), SCALE),
                VIEW,
                |min, max| {
                    collect_anchors(
                        &board,
                        &index,
                        &visible,
                        &hidden,
                        None,
                        (min, max),
                        LabelSize {
                            pixels_per_mm: SCALE,
                            pixels_per_point: 1.0,
                        },
                    )
                },
            );
            found = anchors.len();
            if set != last {
                let segments = etcharion_render::label_segments(
                    &anchors,
                    etcharion_render::Camera {
                        centre: camera(step),
                        scale: SCALE,
                    },
                    1.0,
                );
                cached_upload += segments.len();
                last = set;
            }
            after.push(start.elapsed().as_secs_f64() * 1e3);
        }
        after.sort_by(f64::total_cmp);
        println!(
            "{frames} pan frames, {found} anchors, {} queries: {:.3} ms -> {:.4} ms, upload {} KiB -> {} KiB",
            cache.builds,
            before[frames / 2],
            after[frames / 2],
            uploaded.load(std::sync::atomic::Ordering::Relaxed) * 32 / 1024,
            cached_upload * 32 / 1024
        );
    }

    #[test]
    fn the_set_fingerprint_ignores_the_camera_and_the_box() {
        let board = board();
        let visible = [true];
        let mut first = LabelCache::default();
        let mut second = LabelCache::default();
        let (_, one) = first.anchors(
            &board,
            &visible,
            (0, None),
            cam([0.0, 0.0], SCALE),
            VIEW,
            |_, _| vec![anchor(1.0), anchor(2.0)],
        );
        // A different pan and a different cell, the same anchors.
        let (_, two) = second.anchors(
            &board,
            &visible,
            (0, None),
            cam([3.0, 0.0], SCALE),
            VIEW,
            |_, _| vec![anchor(1.0), anchor(2.0)],
        );
        assert_eq!(one, two, "the buffer key follows the labels, not the view");
    }
}
