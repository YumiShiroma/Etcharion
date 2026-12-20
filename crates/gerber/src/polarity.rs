//! Clear polarity: the `%LPC*%` areas that cut copper out of a layer.
//!
//! A Gerber film is painted in order, and a clear object erases what the
//! objects before it painted. Exporters use that for a polygon pour: the pour
//! arrives as one region, and the clearance around every pad and track arrives
//! as a clear region after it.
//!
//! The renderer keeps objects by kind rather than by file order, so it cannot
//! paint an erase at the right moment. The reader resolves the polarity instead
//! and hands the model the copper that remains: a clear area is subtracted from
//! the copper drawn before it, and the clear objects themselves are dropped.
//!
//! Regions keep their region form when cut; a flash, trace or arc that overlaps
//! a later clear becomes its filled outline minus the clear area, a region with
//! the resulting holes. Objects with no outline (an unsupported aperture) or a
//! boolean that cannot be built stay as they were and are counted in
//! `over_artwork` rather than silently erased.

use std::collections::{BTreeSet, HashMap};

use etcharion_geom::boolean::boolean;
use etcharion_geom::{BooleanOp, Compound, stroke};
use etcharion_model::{GraphicObject, Layer, ObjectKind, Point, Ring};

/// A stroked clearance shape: its width and its path relative to the first
/// point, so two copies of one arc share one offset.
type StrokeShape = (i64, Vec<(i64, i64)>);

/// One object, copied out of the layer so the layer can be rebuilt.
struct Description {
    kind: ObjectKind,
    aperture: u32,
    width: etcharion_model::Nm,
    points: Vec<Point>,
    holes: Vec<Ring>,
    clear: bool,
    attributes: u32,
}

/// What resolving the polarity did.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Resolved {
    /// Regions that lost part of themselves to a clear area.
    pub cut: usize,
    /// Traces and pads a clear area covers: geometry the file erases and this
    /// reader does not remove. Not zero means the layer is only partly
    /// understood.
    pub over_artwork: usize,
}

/// Subtracts every clear area from the regions drawn before it.
pub(crate) fn resolve(layer: &mut Layer) -> Resolved {
    // The aperture outline is the same for every flash of a code; a mask layer
    // flashes one macro tens of thousands of times, and rebuilding its rings
    // per object was the whole cost of opening the file.
    let mut outlines = HashMap::new();
    let mut strokes = HashMap::new();
    let clears = layer
        .objects
        .iter()
        .enumerate()
        .filter(|(_, object)| object.clear)
        .map(|(index, object)| {
            (
                index,
                clear_rings(layer, object, &mut outlines, &mut strokes),
            )
        })
        .filter(|(_, rings)| !rings.is_empty())
        .collect::<Vec<_>>();
    if clears.is_empty() {
        return Resolved::default();
    }
    let grid = ClearGrid::new(&clears);

    let mut fresh = shell(layer);
    let mut changed = 0;
    let mut over_artwork = 0;
    for (index, description) in describe(layer).into_iter().enumerate() {
        if description.clear {
            continue;
        }
        let cut = if description.kind == ObjectKind::Region {
            cut_region(&description, &grid, index, &mut fresh)
        } else {
            cut_artwork(
                layer,
                index,
                &description,
                &grid,
                &mut fresh,
                &mut outlines,
                &mut strokes,
            )
        };
        if !cut {
            if description.kind != ObjectKind::Region && covers_artwork(layer, index, &grid) {
                over_artwork += 1;
            }
            add(
                &mut fresh,
                &description,
                &description.points,
                &description.holes,
            );
        }
        changed += usize::from(cut);
    }
    *layer = fresh;
    Resolved {
        cut: changed,
        over_artwork,
    }
}

/// Whether a non-region object has a point inside a later clear area.
fn covers_artwork(layer: &Layer, index: usize, grid: &ClearGrid<'_>) -> bool {
    let object = &layer.objects[index];
    let points = layer.object_points(object);
    points.iter().any(|point| grid.covers(point, index))
}

/// Subtracts the later clear areas from a flash, trace, arc or polygon.
///
/// The object's filled outline becomes one or more regions with the clear
/// area removed; a trace or pad that the clear area covers completely leaves
/// no objects behind.
fn cut_artwork(
    layer: &Layer,
    index: usize,
    description: &Description,
    grid: &ClearGrid<'_>,
    fresh: &mut Layer,
    outlines: &mut HashMap<u32, Vec<Ring>>,
    strokes: &mut HashMap<StrokeShape, Vec<Ring>>,
) -> bool {
    let subject = clear_rings(layer, &layer.objects[index], outlines, strokes);
    if subject.is_empty() {
        return false;
    }
    let mut min = [i64::MAX, i64::MAX];
    let mut max = [i64::MIN, i64::MIN];
    for ring in &subject {
        let (low, high) = extent(ring);
        for axis in 0..2 {
            min[axis] = min[axis].min(low[axis]);
            max[axis] = max[axis].max(high[axis]);
        }
    }
    let clip = grid.clip(min, max, index);
    if clip.is_empty() {
        return false;
    }
    let Ok(result) = boolean(&subject, &clip, BooleanOp::Subtract) else {
        return false;
    };
    for compound in &result {
        if compound.outer.len() < 3 {
            continue;
        }
        let refs = compound.holes.iter().map(Vec::as_slice).collect::<Vec<_>>();
        fresh.add_object_with_polarity(
            ObjectKind::Region,
            0,
            etcharion_model::Nm::ZERO,
            &compound.outer,
            &refs,
            false,
        );
        if let Some(object) = fresh.objects.last_mut() {
            object.attributes = description.attributes;
        }
    }
    true
}

/// True when the point lies inside the ring, by the even-odd rule.
fn inside(ring: &[Point], point: &Point) -> bool {
    let mut inside = false;
    let mut previous = ring.last();
    for current in ring {
        if let Some(previous) = previous {
            let crosses = (current.y.get() > point.y.get()) != (previous.y.get() > point.y.get());
            if crosses {
                let x = (previous.x.get().saturating_sub(current.x.get())) as f64
                    * (point.y.get().saturating_sub(current.y.get())) as f64
                    / (previous.y.get().saturating_sub(current.y.get())) as f64
                    + current.x.get() as f64;
                if (point.x.get() as f64) < x {
                    inside = !inside;
                }
            }
        }
        previous = Some(current);
    }
    inside
}

/// A grid over the clear rings, so a region asks only about its neighbours.
///
/// A mask export is the worst case for this pass: thousands of small regions
/// and tens of thousands of clear openings between them. Every region testing
/// every clear ring is quadratic and cost half a minute on a real board; the
/// grid lets each region look at the few rings near it. A ring too large to
/// live in a handful of cells goes to `big` and is always a candidate.
struct ClearGrid<'a> {
    clears: &'a [(usize, Vec<Ring>)],
    cell: i64,
    cells: HashMap<(i64, i64), Vec<u32>>,
    big: Vec<u32>,
    boxes: Vec<([i64; 2], [i64; 2])>,
    entries: Vec<(usize, usize)>,
}

impl<'a> ClearGrid<'a> {
    fn new(clears: &'a [(usize, Vec<Ring>)]) -> Self {
        // Two millimetres: a mask opening is far smaller, a pour is far larger.
        let cell = 2_000_000;
        let mut entries = Vec::new();
        let mut boxes = Vec::new();
        for (clear, (_, rings)) in clears.iter().enumerate() {
            for (ring, _) in rings.iter().enumerate() {
                entries.push((clear, ring));
                boxes.push(extent(&rings[ring]));
            }
        }
        let mut cells: HashMap<(i64, i64), Vec<u32>> = HashMap::new();
        let mut big = Vec::new();
        for (index, (low, high)) in boxes.iter().enumerate() {
            let (x0, x1) = (low[0].div_euclid(cell), high[0].div_euclid(cell));
            let (y0, y1) = (low[1].div_euclid(cell), high[1].div_euclid(cell));
            if (x1 - x0 + 1).saturating_mul(y1 - y0 + 1) > 64 {
                big.push(index as u32);
                continue;
            }
            for x in x0..=x1 {
                for y in y0..=y1 {
                    cells.entry((x, y)).or_default().push(index as u32);
                }
            }
        }
        Self {
            clears,
            cell,
            cells,
            big,
            boxes,
            entries,
        }
    }

    /// Whether a clear ring drawn after `after` contains `point`.
    fn covers(&self, point: &Point, after: usize) -> bool {
        let cell = (
            point.x.get().div_euclid(self.cell),
            point.y.get().div_euclid(self.cell),
        );
        let hit = |index: u32| {
            let (clear, ring) = self.entries[index as usize];
            let (at, group) = &self.clears[clear];
            if *at <= after {
                return false;
            }
            let (low, high) = self.boxes[index as usize];
            if point.x.get() < low[0]
                || point.x.get() > high[0]
                || point.y.get() < low[1]
                || point.y.get() > high[1]
            {
                return false;
            }
            inside(&group[ring], point)
        };
        self.cells
            .get(&cell)
            .is_some_and(|list| list.iter().any(|&index| hit(index)))
            || self.big.iter().any(|&index| hit(index))
    }

    /// The clear rings that meet the box and were drawn after `after`.
    ///
    /// A ring that spans many cells is listed more than once; the set keeps the
    /// clip list free of repeats, which the boolean would read as a doubled
    /// cut.
    fn clip(&self, min: [i64; 2], max: [i64; 2], after: usize) -> Vec<Ring> {
        let mut seen = BTreeSet::new();
        let mut rings = Vec::new();
        let (x0, x1) = (min[0].div_euclid(self.cell), max[0].div_euclid(self.cell));
        let (y0, y1) = (min[1].div_euclid(self.cell), max[1].div_euclid(self.cell));
        let take = |index: u32, seen: &mut BTreeSet<u32>, rings: &mut Vec<Ring>| {
            if !seen.insert(index) {
                return;
            }
            let (clear, ring) = self.entries[index as usize];
            let (at, group) = &self.clears[clear];
            if *at <= after {
                return;
            }
            let (low, high) = self.boxes[index as usize];
            if low[0] <= max[0] && high[0] >= min[0] && low[1] <= max[1] && high[1] >= min[1] {
                rings.push(open(&group[ring]));
            }
        };
        for x in x0..=x1 {
            for y in y0..=y1 {
                if let Some(list) = self.cells.get(&(x, y)) {
                    for &index in list {
                        take(index, &mut seen, &mut rings);
                    }
                }
            }
        }
        for &index in &self.big {
            take(index, &mut seen, &mut rings);
        }
        rings
    }
}

/// Adds the region with the clear areas that follow it cut away.
///
/// Returns false when there was nothing to cut, so the caller adds the region
/// as it was.
fn cut_region(
    description: &Description,
    grid: &ClearGrid<'_>,
    index: usize,
    fresh: &mut Layer,
) -> bool {
    if description.points.len() < 3 {
        return false;
    }
    let (min, max) = extent(&description.points);
    let clip = grid.clip(min, max, index);
    if clip.is_empty() {
        return false;
    }
    let mut subject = vec![open(&description.points)];
    subject.extend(description.holes.iter().map(|hole| open(hole)));
    let Ok(result) = boolean(&subject, &clip, BooleanOp::Subtract) else {
        return false;
    };
    for compound in &result {
        add_compound(fresh, description, compound);
    }
    true
}

/// A ring as the kernel reads it: a repeated closing point is not a vertex.
fn open(ring: &[Point]) -> Ring {
    let mut ring = ring.to_vec();
    if ring.len() > 1 && ring.first() == ring.last() {
        ring.pop();
    }
    ring
}

/// Adds one outer ring and its holes as a region.
fn add_compound(fresh: &mut Layer, description: &Description, compound: &Compound) {
    if compound.outer.len() < 3 {
        return;
    }
    add(fresh, description, &compound.outer, &compound.holes);
}

fn add(fresh: &mut Layer, description: &Description, points: &[Point], holes: &[Ring]) {
    // A flash carries one point, a trace two; only an empty one is wrong.
    if points.is_empty() {
        return;
    }
    let refs = holes.iter().map(Vec::as_slice).collect::<Vec<_>>();
    fresh.add_object_with_polarity(
        description.kind,
        description.aperture,
        description.width,
        points,
        &refs,
        false,
    );
    if let Some(object) = fresh.objects.last_mut() {
        object.attributes = description.attributes;
    }
}

/// The rings a clear object erases.
fn clear_rings(
    layer: &Layer,
    object: &GraphicObject,
    outlines: &mut HashMap<u32, Vec<Ring>>,
    strokes: &mut HashMap<StrokeShape, Vec<Ring>>,
) -> Vec<Ring> {
    match object.kind {
        ObjectKind::Region => {
            let points = layer.object_points(object);
            if points.len() < 3 {
                return Vec::new();
            }
            let mut rings = vec![points.to_vec()];
            rings.extend(layer.object_holes(object).map(<[Point]>::to_vec));
            rings
        }
        ObjectKind::Trace | ObjectKind::Arc | ObjectKind::Polygon => {
            let points = layer.object_points(object);
            if points.len() < 2 {
                return Vec::new();
            }
            // A mask draws the same clearance arc thousands of times at
            // different places; offsetting it once and moving the result is
            // the difference between seconds and milliseconds.
            let origin = points[0];
            let key = (
                object.width.get(),
                points
                    .iter()
                    .map(|point| {
                        (
                            point.x.get().saturating_sub(origin.x.get()),
                            point.y.get().saturating_sub(origin.y.get()),
                        )
                    })
                    .collect::<Vec<_>>(),
            );
            let local = strokes.entry(key).or_insert_with(|| {
                let local_points = points
                    .iter()
                    .map(|point| {
                        Point::new(
                            etcharion_model::Nm::new(point.x.get().saturating_sub(origin.x.get())),
                            etcharion_model::Nm::new(point.y.get().saturating_sub(origin.y.get())),
                        )
                    })
                    .collect::<Vec<_>>();
                stroke(&local_points, object.width)
                    .map(|compounds| compounds.into_iter().map(|c| c.outer).collect())
                    .unwrap_or_default()
            });
            local
                .iter()
                .map(|ring| {
                    ring.iter()
                        .map(|point| {
                            Point::new(
                                etcharion_model::Nm::new(
                                    point.x.get().saturating_add(origin.x.get()),
                                ),
                                etcharion_model::Nm::new(
                                    point.y.get().saturating_add(origin.y.get()),
                                ),
                            )
                        })
                        .collect()
                })
                .collect()
        }
        ObjectKind::Flash => {
            let Some(centre) = layer.object_points(object).first().copied() else {
                return Vec::new();
            };
            let local = outlines.entry(object.aperture).or_insert_with(|| {
                layer
                    .apertures
                    .get(&object.aperture)
                    .and_then(|aperture| aperture.shape.outline())
                    .unwrap_or_default()
            });
            local
                .iter()
                .map(|ring| {
                    ring.iter()
                        .map(|point| {
                            Point::new(
                                etcharion_model::Nm::new(
                                    centre.x.get().saturating_add(point.x.get()),
                                ),
                                etcharion_model::Nm::new(
                                    centre.y.get().saturating_add(point.y.get()),
                                ),
                            )
                        })
                        .collect()
                })
                .collect()
        }
    }
}

/// Copies every object out, so the layer can be rebuilt from scratch.
fn describe(layer: &Layer) -> Vec<Description> {
    layer
        .objects
        .iter()
        .map(|object| Description {
            kind: object.kind,
            aperture: object.aperture,
            width: object.width,
            points: layer.object_points(object).to_vec(),
            holes: layer.object_holes(object).map(<[Point]>::to_vec).collect(),
            clear: object.clear,
            attributes: object.attributes,
        })
        .collect()
}

/// An empty layer with the same identity, colours and tools.
fn shell(layer: &Layer) -> Layer {
    let mut fresh = Layer::with_type(layer.name.clone(), layer.ty, layer.side);
    fresh.colors = layer.colors;
    fresh.polarity = layer.polarity;
    fresh.apertures = layer.apertures.clone();
    fresh.drill_tools = layer.drill_tools.clone();
    fresh.attributes = layer.attributes.clone();
    fresh.attribute_sets = layer.attribute_sets.clone();
    fresh.physical_order = layer.physical_order;
    fresh
}

fn extent(points: &[Point]) -> ([i64; 2], [i64; 2]) {
    let mut min = [i64::MAX, i64::MAX];
    let mut max = [i64::MIN, i64::MIN];
    for point in points {
        min[0] = min[0].min(point.x.get());
        min[1] = min[1].min(point.y.get());
        max[0] = max[0].max(point.x.get());
        max[1] = max[1].max(point.y.get());
    }
    (min, max)
}

#[cfg(test)]
mod grid_tests {
    use super::*;

    fn point(x: i64, y: i64) -> Point {
        Point::new(etcharion_model::Nm::new(x), etcharion_model::Nm::new(y))
    }

    /// A millimetre square ring at `(x, y)`, as clear rings are measured.
    fn square(x: i64, y: i64, size: i64) -> Ring {
        vec![
            point(x, y),
            point(x + size, y),
            point(x + size, y + size),
            point(x, y + size),
        ]
    }

    #[test]
    fn a_ring_spanning_cells_is_offered_once() {
        // Ten millimetres across at a two-millimetre cell: the ring is listed in
        // many cells and must still cut once.
        let clears = vec![(
            5,
            vec![square(0, 0, 10_000_000), square(20_000_000, 0, 1_000_000)],
        )];
        let grid = ClearGrid::new(&clears);
        let rings = grid.clip([0, 0], [30_000_000, 2_000_000], 0);
        assert_eq!(rings.len(), 2, "one ring per clear, not one per cell");
    }

    #[test]
    fn a_clear_before_the_object_is_ignored() {
        let clears = vec![(5, vec![square(0, 0, 1_000_000)])];
        let grid = ClearGrid::new(&clears);
        assert_eq!(grid.clip([0, 0], [1_000_000, 1_000_000], 4).len(), 1);
        assert!(grid.clip([0, 0], [1_000_000, 1_000_000], 5).is_empty());
    }

    #[test]
    fn a_repeated_clear_stroke_is_moved_as_a_whole() {
        // The mask repeats one clearance thousands of times; the outline is
        // offset once and moved, so a moved copy must be the same shape shifted.
        use etcharion_model::{Layer, LayerKind, LayerSide, Nm, ObjectKind};
        let mut layer = Layer::new("mask", LayerKind::SolderMask, LayerSide::Top);
        let a = [point(0, 0), point(1_000_000, 0)];
        let b = [point(5_000_000, 2_000_000), point(6_000_000, 2_000_000)];
        layer.add_object_with_polarity(ObjectKind::Trace, 0, Nm::new(200_000), &a, &[], true);
        layer.add_object_with_polarity(ObjectKind::Trace, 0, Nm::new(200_000), &b, &[], true);
        let mut outlines = HashMap::new();
        let mut strokes = HashMap::new();
        let first = clear_rings(&layer, &layer.objects[0], &mut outlines, &mut strokes);
        let second = clear_rings(&layer, &layer.objects[1], &mut outlines, &mut strokes);
        assert_eq!(first.len(), second.len());
        for (one, two) in first.iter().zip(second.iter()) {
            assert_eq!(one.len(), two.len());
            for (from, to) in one.iter().zip(two.iter()) {
                assert_eq!(to.x.get() - from.x.get(), 5_000_000);
                assert_eq!(to.y.get() - from.y.get(), 2_000_000);
            }
        }
    }

    /// The ring as a comparable value: its points in order, in nanometres.
    fn signature(ring: &Ring) -> Vec<(i64, i64)> {
        ring.iter()
            .map(|point| (point.x.get(), point.y.get()))
            .collect()
    }

    fn signatures(rings: Vec<Ring>) -> Vec<Vec<(i64, i64)>> {
        let mut out: Vec<Vec<(i64, i64)>> = rings.iter().map(signature).collect();
        out.sort();
        out
    }

    proptest::proptest! {
        /// The grid is an index, not a filter: it must offer exactly the rings
        /// the old linear scan did, for any placement and any query box.
        #[test]
        fn the_grid_offers_the_same_rings_as_a_linear_scan(
            rings in proptest::collection::vec(
                (0_i64..20, 0_i64..20, 1_i64..5, 0_usize..3),
                0..20,
            ),
            (qx, qy) in (0_i64..20, 0_i64..20),
            (qw, qh) in (1_i64..8, 1_i64..8),
            after in 0_usize..3,
        ) {
            let clears = rings
                .iter()
                .map(|(x, y, size, at)| {
                    (
                        *at,
                        vec![square(x * 1_000_000, y * 1_000_000, size * 1_000_000)],
                    )
                })
                .collect::<Vec<_>>();
            let grid = ClearGrid::new(&clears);
            let min = [qx * 1_000_000, qy * 1_000_000];
            let max = [(qx + qw) * 1_000_000, (qy + qh) * 1_000_000];
            let from_grid = signatures(grid.clip(min, max, after));
            let mut linear = Vec::new();
            for (at, group) in &clears {
                if *at <= after {
                    continue;
                }
                for ring in group {
                    let (low, high) = extent(ring);
                    if low[0] <= max[0] && high[0] >= min[0] && low[1] <= max[1] && high[1] >= min[1] {
                        linear.push(open(ring));
                    }
                }
            }
            proptest::prop_assert_eq!(from_grid, signatures(linear));
        }
    }

    #[test]
    fn a_point_inside_a_clear_is_covered() {
        let clears = vec![(5, vec![square(0, 0, 4_000_000)])];
        let grid = ClearGrid::new(&clears);
        assert!(grid.covers(&point(2_000_000, 2_000_000), 1));
        assert!(!grid.covers(&point(9_000_000, 9_000_000), 1));
        assert!(!grid.covers(&point(2_000_000, 2_000_000), 9));
    }
}
