//! The pad stack: the holes in view and the outline of the pad under each.
//!
//! A pad stack is an annotation, not board geometry: for every drill hole on
//! screen it draws the hole and the outline of the pad it lands in, so the
//! annular ring reads at a glance. The outlines describe the board, not the
//! camera, so they are cached here per board and visible-layer set, and the
//! holes of one frame are written into one reused buffer.
//!
//! What invalidates what: a board edit moves the identity and the revision, so
//! every hole is looked up again; a layer toggle changes the visible flags,
//! which are part of the key because a hidden copper layer is a different pad
//! for the same hole. The camera is not part of any key — the holes are culled
//! per frame and the outlines are relative to their hole — so a pan costs the
//! cull and nothing else.

use std::collections::HashMap;

use etcharion_model::{Board, LayerKind, Nm, ObjectKind, Point};
use etcharion_render::PickIndex;

use crate::shared::SharedBoard;

/// How many holes the pad stack draws.
const MAX_STACKS: usize = 300;

/// How many hole outlines the pad stack keeps before it starts again.
///
/// Panning across a board would otherwise keep one entry per hole ever seen.
/// The cap is well above the hundred holes a screenful holds, so a normal pan
/// hits it only after crossing most of a large board, and the rebuild is the
/// one frame that asks the index again.
const MAX_CACHED_HOLES: usize = 4096;

/// One hole the pad stack draws.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct StackHole {
    /// Where the hole is, in world millimetres.
    pub(crate) world: [f32; 2],
    /// Its diameter, in millimetres.
    pub(crate) diameter_mm: f32,
    /// The model point the outline cache is keyed by.
    pub(crate) at: Point,
}

/// The holes of this frame, and the buffer they are built into.
///
/// The stack used to walk every object of every visible drill layer and push
/// into a fresh `Vec` on each frame. Both the walk and the buffer are gone: the
/// pick index answers the canvas box, and the entries are reused frame to frame.
#[derive(Default)]
pub(crate) struct PadStack {
    holes: Vec<StackHole>,
    /// Holes the last call found; a test reads it.
    pub(crate) found: usize,
}

impl PadStack {
    /// The holes of visible drill layers inside `box_mm`, on screen, capped.
    ///
    /// `on_screen` is the exact point test the stack has always used, and the
    /// walk visits the drill layers only: a layer that is not a drill has no
    /// stack. The list is reused, so a frame allocates nothing for the holes.
    ///
    /// The pick index was measured on the same fixture and is not used here: a
    /// query for the canvas box plus its sort cost 1.55 ms in debug against
    /// 0.08 ms for this walk, on 8 192 objects and 1 254 candidates, because a
    /// drill layer is short and its objects are points (see
    /// `docs/benchmarks.md`).
    pub(crate) fn holes(
        &mut self,
        board: &Board,
        visible: &[bool],
        box_mm: (Point, Point),
        on_screen: impl Fn([f32; 2]) -> bool,
    ) -> &[StackHole] {
        self.holes.clear();
        let (min, max) = (
            [box_mm.0.x.to_mm() as f32, box_mm.0.y.to_mm() as f32],
            [box_mm.1.x.to_mm() as f32, box_mm.1.y.to_mm() as f32],
        );
        let inside = |world: [f32; 2]| {
            world[0] >= min[0]
                && world[0] <= max[0]
                && world[1] >= min[1]
                && world[1] <= max[1]
                && on_screen(world)
        };
        for (index, layer) in board.layers.iter().enumerate() {
            if layer.kind() != LayerKind::Drill || !visible.get(index).copied().unwrap_or(true) {
                continue;
            }
            for object in &layer.objects {
                let Some(at) = layer.object_points(object).first().copied() else {
                    continue;
                };
                let world = [at.x.get() as f32 / 1e6, at.y.get() as f32 / 1e6];
                if !inside(world) {
                    continue;
                }
                let diameter = match layer.apertures.get(&object.aperture).map(|a| &a.shape) {
                    Some(etcharion_model::ApertureShape::Circle { diameter }) => diameter.get(),
                    _ => object.width.get(),
                };
                if diameter <= 0 {
                    continue;
                }
                self.holes.push(StackHole {
                    world,
                    diameter_mm: diameter as f32 / 1e6,
                    at,
                });
                if self.holes.len() >= MAX_STACKS {
                    break;
                }
            }
            if self.holes.len() >= MAX_STACKS {
                break;
            }
        }
        self.found = self.holes.len();
        &self.holes
    }
}

/// The outline the stack draws for one hole.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum PadRings {
    /// A round pad: one circle, drawn as a circle.
    Circle {
        /// Its radius, in millimetres.
        radius_mm: f32,
    },
    /// Any other shape, as rings in millimetres relative to the hole.
    Rings(Vec<Vec<[f32; 2]>>),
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
    /// The outline per hole, as the shape the stack draws.
    outlines: HashMap<(i64, i64), Option<PadRings>>,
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
        holes: impl Iterator<Item = Point>,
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
            let rings = pad_outline(board, index, visible, hole);
            self.outlines.insert(key, rings);
        }
    }

    /// The outline of the pad a hole lands in, once it has been prepared.
    pub(crate) fn shape(&self, hole: Point) -> Option<&PadRings> {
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
) -> Option<PadRings> {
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
    let (_, shape) = best?;
    // A round pad is one circle: the stack draws it with the circle primitive
    // instead of building its sixty-four-point outline on every frame. Any
    // other shape keeps its rings, converted to millimetres once here.
    if let etcharion_model::ApertureShape::Circle { diameter } = shape {
        return Some(PadRings::Circle {
            radius_mm: diameter.get() as f32 / 2e6,
        });
    }
    let rings = shape.outline()?;
    Some(PadRings::Rings(rings_in_mm(&rings)))
}

/// The rings of a pad in millimetres, relative to its centre.
///
/// The stack drew each ring by converting its points from nanometres on every
/// frame, sixty-four conversions per ring at the model's circle resolution; the
/// conversion belongs with the cache, not with the paint.
fn rings_in_mm(rings: &[Vec<Point>]) -> Vec<Vec<[f32; 2]>> {
    rings
        .iter()
        .map(|ring| {
            ring.iter()
                .map(|point| [point.x.get() as f32 / 1e6, point.y.get() as f32 / 1e6])
                .collect()
        })
        .collect()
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

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui;
    use etcharion_model::{ApertureShape, Nm};
    use etcharion_model::{Deg, Layer, LayerSide};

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

        cache.prepare(&shared, &index, &visible, holes.iter().copied());
        assert_eq!(cache.built, 3, "the first frame asks about three holes");
        let rings = cache.shape(holes[0]).expect("the copper pad").clone();
        assert_eq!(
            rings,
            pad_outline(&shared, &index, &visible, holes[0]).expect("the same pad"),
            "the cache keeps the outline the index gives"
        );

        cache.prepare(&shared, &index, &visible, holes.iter().copied());
        assert_eq!(cache.built, 0, "an unchanged board builds nothing");
        assert_eq!(
            cache.shape(holes[0]).expect("the cached pad"),
            &rings,
            "the same rings come back"
        );

        // A hidden mask layer is a different answer for the same hole, so the
        // flags are part of the key.
        cache.prepare(&shared, &index, &[true, false, true], holes.iter().copied());
        assert_eq!(cache.built, 3, "a visibility change rebuilds");
    }

    #[test]
    fn a_pad_edit_rebuilds_the_outlines() {
        let (board, holes) = padded_holes(1);
        let mut shared = SharedBoard::new(board);
        let index = PickIndex::build(&shared);
        let visible = [true, true, true];
        let mut cache = PadOutlines::default();
        cache.prepare(&shared, &index, &visible, holes.iter().copied());
        assert_eq!(cache.built, 1);

        shared.layers[0]
            .apertures
            .get_mut(&10)
            .expect("the pad aperture")
            .shape = etcharion_model::ApertureShape::Circle {
            diameter: Nm::new(900_000),
        };
        cache.prepare(&shared, &index, &visible, holes.iter().copied());
        assert_eq!(cache.built, 1, "the revision moved, so the answer did");
    }
    /// The measurement behind `docs/metrics-log.md` 0.0.708.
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
        cache.prepare(&shared, &index, &visible, holes.iter().copied());
        let mut samples = Vec::new();
        for _ in 0..10 {
            let start = std::time::Instant::now();
            let mut outlines = Vec::new();
            for hole in &holes {
                outlines.push(cache.shape(*hole));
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

    /// A drill layer of holes on a grid, with a copper pad under each.
    fn drill_grid(columns: i64, rows: i64) -> Board {
        drill_grid_at(columns, rows, 2)
    }

    /// The same on a grid of `pitch` millimetres.
    fn drill_grid_at(columns: i64, rows: i64, pitch: i64) -> Board {
        let mut copper = Layer::new("F.Cu", LayerKind::Copper, LayerSide::Top);
        copper.apertures.insert(
            10,
            etcharion_model::Aperture {
                code: 10,
                shape: etcharion_model::ApertureShape::Circle {
                    diameter: Nm::new(600_000),
                },
            },
        );
        let mut drill = Layer::new("board.drl", LayerKind::Drill, LayerSide::None);
        drill.apertures.insert(
            1,
            etcharion_model::Aperture {
                code: 1,
                shape: etcharion_model::ApertureShape::Circle {
                    diameter: Nm::new(300_000),
                },
            },
        );
        for row in 0..rows {
            for column in 0..columns {
                let point = Point::new(
                    Nm::new(column * pitch * 1_000_000),
                    Nm::new(row * pitch * 1_000_000),
                );
                copper.add_object(ObjectKind::Flash, 10, Nm::ZERO, &[point], &[]);
                drill.add_object(ObjectKind::Flash, 1, Nm::ZERO, &[point], &[]);
            }
        }
        let mut board = Board::new();
        board.push(copper);
        board.push(drill);
        board
    }

    /// The scan the stack used to write inline: every object of every visible
    /// drill layer, then the screen test.
    fn slow_holes(
        board: &Board,
        visible: &[bool],
        on_screen: &impl Fn([f32; 2]) -> bool,
    ) -> Vec<([f32; 2], f32, Point)> {
        let mut holes = Vec::new();
        for (index, layer) in board.layers.iter().enumerate() {
            if layer.kind() != LayerKind::Drill || !visible.get(index).copied().unwrap_or(true) {
                continue;
            }
            for object in &layer.objects {
                let Some(at) = layer.object_points(object).first().copied() else {
                    continue;
                };
                let world = [at.x.get() as f32 / 1e6, at.y.get() as f32 / 1e6];
                if !on_screen(world) {
                    continue;
                }
                let diameter = match layer.apertures.get(&object.aperture).map(|a| &a.shape) {
                    Some(ApertureShape::Circle { diameter }) => diameter.get(),
                    _ => object.width.get(),
                };
                if diameter <= 0 {
                    continue;
                }
                holes.push((world, diameter as f32 / 1e6, at));
                if holes.len() >= MAX_STACKS {
                    break;
                }
            }
            if holes.len() >= MAX_STACKS {
                break;
            }
        }
        holes
    }

    fn box_of(low: [f32; 2], high: [f32; 2]) -> (Point, Point) {
        let point = |world: [f32; 2]| {
            Point::new(
                Nm::new((f64::from(world[0]) * 1e6) as i64),
                Nm::new((f64::from(world[1]) * 1e6) as i64),
            )
        };
        (point(low), point(high))
    }

    #[test]
    fn a_round_pad_is_one_circle_and_any_other_shape_keeps_its_rings() {
        let (board, holes) = padded_holes(1);
        let shared = SharedBoard::new(board);
        let index = PickIndex::build(&shared);
        let mut cache = PadOutlines::default();
        // With the mask hidden the round copper pad wins; with it visible the
        // larger rectangular opening does.
        cache.prepare(&shared, &index, &[true, false, true], holes.iter().copied());
        assert_eq!(
            cache.shape(holes[0]),
            Some(&PadRings::Circle { radius_mm: 0.3 }),
            "a round pad is stored as its radius"
        );
        cache.prepare(&shared, &index, &[true, true, true], holes.iter().copied());
        let Some(PadRings::Rings(rings)) = cache.shape(holes[0]) else {
            panic!("a rectangular pad keeps its rings");
        };
        assert_eq!(rings.len(), 1, "one ring for a plain rectangle");
        assert!(rings[0].len() >= 4, "and it is a real outline");
    }

    #[test]
    fn the_stack_finds_the_same_holes_as_the_drill_walk() {
        let board = drill_grid(80, 50);
        let shared = SharedBoard::new(board);
        let visible = [true, true];
        for (low, high) in [
            ([0.0, 0.0], [158.0, 98.0]),
            ([40.0, 40.0], [60.0, 50.0]),
            ([-10.0, -10.0], [-1.0, -1.0]),
        ] {
            let inside = |world: [f32; 2]| {
                world[0] >= low[0]
                    && world[0] <= high[0]
                    && world[1] >= low[1]
                    && world[1] <= high[1]
            };
            let before = slow_holes(&shared, &visible, &inside);
            let mut stack = PadStack::default();
            let holes = stack.holes(&shared, &visible, box_of(low, high), inside);
            let after: Vec<([f32; 2], f32, Point)> = holes
                .iter()
                .map(|hole| (hole.world, hole.diameter_mm, hole.at))
                .collect();
            assert_eq!(
                before, after,
                "the same holes in the same order in {low:?}..{high:?}"
            );
        }
    }

    #[test]
    fn the_stack_stops_at_its_cap_and_skips_a_hidden_drill_layer() {
        let board = drill_grid(80, 50);
        let shared = SharedBoard::new(board);
        let mut stack = PadStack::default();
        let all = |_: [f32; 2]| true;
        let holes = stack.holes(
            &shared,
            &[true, true],
            box_of([0.0, 0.0], [200.0, 120.0]),
            all,
        );
        assert_eq!(holes.len(), MAX_STACKS, "a field of holes stops at the cap");
        let holes = stack.holes(
            &shared,
            &[true, false],
            box_of([0.0, 0.0], [200.0, 120.0]),
            all,
        );
        assert!(holes.is_empty(), "a hidden drill layer draws no stack");
    }

    /// Why the drill walk stays: the index query over the same box, measured.
    ///
    /// Kept so the refusal can be re-checked if the tree or its query changes.
    #[test]
    #[ignore]
    fn the_index_query_costs_more_than_the_drill_walk() {
        let board = drill_grid_at(64, 64, 4);
        let objects = board.object_count();
        let shared = SharedBoard::new(board);
        let index = PickIndex::build(&shared);
        let visible = [true, true];
        let (low, high) = ([20.0, 20.0], [148.0, 92.0]);
        let inside = |world: [f32; 2]| {
            world[0] >= low[0] && world[0] <= high[0] && world[1] >= low[1] && world[1] <= high[1]
        };
        let mut walk = Vec::new();
        let mut query = Vec::new();
        let mut stack = PadStack::default();
        for _ in 0..20 {
            let start = std::time::Instant::now();
            let found = stack
                .holes(&shared, &visible, box_of(low, high), inside)
                .len();
            walk.push(start.elapsed().as_secs_f64() * 1e3);
            let start = std::time::Instant::now();
            let (min, max) = box_of(low, high);
            let mut hits = index.query(&shared, min, max, &visible, None, usize::MAX);
            hits.sort_unstable_by_key(|hit| (hit.layer as u32, hit.object as u32));
            hits.retain(|hit| {
                shared
                    .layers
                    .get(hit.layer)
                    .is_some_and(|layer| layer.kind() == LayerKind::Drill)
            });
            assert_eq!(hits.len().min(MAX_STACKS), found);
            query.push(start.elapsed().as_secs_f64() * 1e3);
        }
        walk.sort_by(f64::total_cmp);
        query.sort_by(f64::total_cmp);
        println!(
            "{objects} objects: drill walk {:.4} ms, index query and sort {:.4} ms",
            walk[10], query[10]
        );
    }

    /// The outline the old path drew, in nanometres, built from the cached one.
    fn outlines_in_nm(shape: &Option<PadRings>) -> Option<Vec<Vec<Point>>> {
        match shape {
            Some(PadRings::Circle { radius_mm }) => Some(vec![
                (0..64)
                    .map(|step| {
                        let angle = std::f32::consts::TAU * step as f32 / 64.0;
                        Point::new(
                            Nm::new((f64::from(radius_mm * angle.cos()) * 1e6) as i64),
                            Nm::new((f64::from(radius_mm * angle.sin()) * 1e6) as i64),
                        )
                    })
                    .collect::<Vec<Point>>(),
            ]),
            Some(PadRings::Rings(rings)) => Some(
                rings
                    .iter()
                    .map(|ring| {
                        ring.iter()
                            .map(|offset| {
                                Point::new(
                                    Nm::new((f64::from(offset[0]) * 1e6) as i64),
                                    Nm::new((f64::from(offset[1]) * 1e6) as i64),
                                )
                            })
                            .collect::<Vec<Point>>()
                    })
                    .collect(),
            ),
            None => None,
        }
    }

    /// The frame the stack used to draw: the walk, the nanometre conversion of
    /// every point and one `Vec` per ring.
    fn frame_before(
        shared: &SharedBoard,
        visible: &[bool],
        outlines: &HashMap<(i64, i64), Option<Vec<Vec<Point>>>>,
        inside: impl Fn([f32; 2]) -> bool + Copy,
    ) -> usize {
        let to_screen = |world: [f32; 2]| egui::pos2(world[0] * 20.0, world[1] * 20.0);
        let stroke = egui::Stroke::new(1.0, egui::Color32::WHITE);
        let found = slow_holes(shared, visible, &inside);
        let mut spots = Vec::new();
        spots.extend(found.iter().map(|(_, _, at)| *at));
        let mut shapes = Vec::new();
        for (world, _, at) in &found {
            if let Some(rings) = outlines
                .get(&(at.x.get(), at.y.get()))
                .and_then(Option::as_ref)
            {
                for ring in rings {
                    let mut points: Vec<egui::Pos2> = ring
                        .iter()
                        .map(|point| {
                            to_screen([
                                world[0] + point.x.get() as f32 / 1e6,
                                world[1] + point.y.get() as f32 / 1e6,
                            ])
                        })
                        .collect();
                    if let Some(first) = points.first().copied() {
                        points.push(first);
                    }
                    shapes.push(egui::Shape::line(points, stroke));
                }
            }
        }
        std::hint::black_box((&spots, &shapes));
        found.len()
    }

    /// The frame the stack draws now: the reused hole buffer, a circle for a
    /// round pad and millimetres for the rest.
    fn frame_after(
        shared: &SharedBoard,
        visible: &[bool],
        outlines: &HashMap<(i64, i64), Option<PadRings>>,
        inside: impl Fn([f32; 2]) -> bool + Copy,
        pitch: f32,
    ) -> usize {
        let to_screen = |world: [f32; 2]| egui::pos2(world[0] * 20.0, world[1] * 20.0);
        let stroke = egui::Stroke::new(1.0, egui::Color32::WHITE);
        let mut stack = PadStack::default();
        let mut shapes = Vec::new();
        let found = stack.holes(shared, visible, box_of([0.0, -10.0], [600.0, 10.0]), inside);
        for hole in found {
            let centre = to_screen(hole.world);
            match outlines
                .get(&(hole.at.x.get(), hole.at.y.get()))
                .and_then(Option::as_ref)
            {
                Some(PadRings::Circle { radius_mm }) => shapes.push(egui::Shape::circle_stroke(
                    centre,
                    radius_mm * pitch,
                    stroke,
                )),
                Some(PadRings::Rings(rings)) => {
                    for ring in rings {
                        let mut points: Vec<egui::Pos2> = ring
                            .iter()
                            .map(|offset| {
                                egui::pos2(
                                    centre.x + offset[0] * pitch,
                                    centre.y - offset[1] * pitch,
                                )
                            })
                            .collect();
                        if let Some(first) = points.first().copied() {
                            points.push(first);
                        }
                        shapes.push(egui::Shape::line(points, stroke));
                    }
                }
                None => {}
            }
        }
        std::hint::black_box(&shapes);
        found.len()
    }

    /// The measurement behind `docs/metrics-log.md` 0.0.836.
    ///
    /// One frame of the stack: the drill walk, the cached outline of each hole
    /// and the stroke of every ring. Before, every outline point was converted
    /// from nanometres and every ring built its own `Vec`; now a round pad is
    /// one circle and the rest are cached in millimetres.
    #[test]
    #[ignore]
    fn three_hundred_holes_measure_the_pad_stack_frame() {
        let (board, points) = padded_holes(300);
        let shared = SharedBoard::new(board);
        let index = PickIndex::build(&shared);
        // The mask hidden, as the stack is usually read: the round copper pad
        // wins, so the circle path is the one measured.
        let visible = [true, false, true];
        let inside = |world: [f32; 2]| world[0] >= 0.0 && world[0] <= 600.0;
        let mut nanometres = HashMap::new();
        let mut millimetres = HashMap::new();
        for at in &points {
            let shape = pad_outline(&shared, &index, &visible, *at);
            nanometres.insert((at.x.get(), at.y.get()), outlines_in_nm(&shape));
            millimetres.insert((at.x.get(), at.y.get()), shape);
        }
        let mut before = Vec::new();
        let mut after = Vec::new();
        let mut holes = 0;
        for _ in 0..20 {
            let start = std::time::Instant::now();
            holes = frame_before(&shared, &visible, &nanometres, inside);
            before.push(start.elapsed().as_secs_f64() * 1e3);
            let start = std::time::Instant::now();
            frame_after(&shared, &visible, &millimetres, inside, 20.0);
            after.push(start.elapsed().as_secs_f64() * 1e3);
        }
        before.sort_by(f64::total_cmp);
        after.sort_by(f64::total_cmp);
        println!(
            "{holes} holes: frame path {:.4} ms -> {:.4} ms",
            before[10], after[10]
        );
    }
}
