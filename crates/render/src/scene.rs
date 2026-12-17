//! Board to GPU geometry.
//!
//! Three primitive kinds cover everything a Gerber file can express:
//!
//! - **traces and arcs** become instanced capsules, one instance per segment;
//! - **flashes** become instanced rounded boxes, one instance per aperture
//!   shape, so a macro flash costs one instance per macro primitive;
//! - **regions** become triangles, triangulated once with their holes.
//!
//! Instances are grouped by layer, and each layer keeps its ranges, so the
//! renderer issues one draw per primitive kind per layer and the compositing
//! order stays predictable.

use std::ops::Range;

use etcharion_model::{ApertureShape, Board, Layer, LayerKind, LayerSide, ObjectKind, Point};

use crate::holes::{
    FlashCut, GatedShapeJob, HoleIndex, HoleQuery, cut_flash_shape, flash_shape_instance,
    flush_gated_shapes, push_cut_flash,
};

/// Nanometres in one millimetre, as a float for geometry maths.
const NM_PER_MM: f32 = 1_000_000.0;

/// One capsule instance.
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
#[repr(C)]
pub struct SegmentInstance {
    /// Segment start, in millimetres.
    pub a: [f32; 2],
    /// Segment end, in millimetres.
    pub b: [f32; 2],
    /// Half stroke width, in millimetres.
    pub half_width: f32,
    /// Padding to keep the stride at 32 bytes.
    pub _pad: f32,
    /// Linear colour.
    pub colour: [f32; 4],
}

impl SegmentInstance {
    /// Bytes of one instance.
    pub const SIZE: u64 = std::mem::size_of::<Self>() as u64;
}

/// One world-space line in the overlay, with the colour it paints in.
///
/// Selection and measurement lines keep the accent; the part frames carry their
/// own side's colours, so they travel in the same buffer but are not forced to
/// the one hue.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OverlayLine {
    /// Start, in millimetres.
    pub a: [f32; 2],
    /// End, in millimetres.
    pub b: [f32; 2],
    /// Linear colour.
    pub colour: [f32; 4],
}

/// One rounded-box instance, used for every flash shape, with an optional
/// round hole cut by the shader.
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
#[repr(C)]
pub struct ShapeInstance {
    /// Centre, in millimetres.
    pub centre: [f32; 2],
    /// Half extent, in millimetres.
    pub half: [f32; 2],
    /// Corner radius, in millimetres.
    pub radius: f32,
    /// Counter-clockwise rotation in radians.
    pub rotation: f32,
    /// Linear colour.
    pub colour: [f32; 4],
    /// Hole centre in the shape's local frame, in millimetres.
    pub hole_centre: [f32; 2],
    /// Hole radius in millimetres; zero means solid.
    pub hole_radius: f32,
    /// Keeps the instance a whole number of eight-byte units.
    pub _pad: f32,
}

impl ShapeInstance {
    /// Bytes of one instance.
    pub const SIZE: u64 = std::mem::size_of::<Self>() as u64;
}

/// One region vertex.
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
#[repr(C)]
pub struct RegionVertex {
    /// Position in millimetres.
    pub position: [f32; 2],
    /// Linear colour.
    pub colour: [f32; 4],
}

impl RegionVertex {
    /// Bytes of one vertex.
    pub const SIZE: u64 = std::mem::size_of::<Self>() as u64;
}

/// A cut pad and the solid pad that replaces it when the drill is hidden.
///
/// The visibility flags are per board layer, so a copper range can choose
/// between the two at draw time without rebuilding the scene.
#[derive(Clone, Debug, Default)]
pub struct GatedRange {
    /// The drill layer that produced the hole.
    pub gate: usize,
    /// Triangles in the gated buffer to draw while the drill is visible.
    pub cut: Range<u32>,
    /// Triangles in the gated buffer to draw while the drill is hidden.
    pub fallback: Range<u32>,
}

/// A cut pad drawn as an instanced shape, and the solid copy shown when the
/// drill layer is hidden.
#[derive(Clone, Debug, Default)]
pub struct GatedShapeRange {
    /// The drill layer that produced the hole.
    pub gate: usize,
    /// Instances in the gated shape buffer drawn while the drill is visible.
    pub cut: Range<u32>,
    /// Instances drawn while the drill is hidden.
    pub fallback: Range<u32>,
}

/// Draw ranges of one layer.
#[derive(Clone, Debug, Default)]
pub struct LayerRange {
    /// The layer's type, which decides its place in the stack.
    pub ty: etcharion_model::LayerType,
    /// Semantic kind, so the viewer can filter documentation layers.
    pub kind: LayerKind,
    /// Board side, so copper can be drawn bottom to top.
    pub side: LayerSide,
    /// Segment instance range.
    pub segments: Range<u32>,
    /// Shape instance range.
    pub shapes: Range<u32>,
    /// Region vertex range, in the draw-coloured buffer.
    pub triangles: Range<u32>,
    /// Outline and macro flash vertices, in the flash-coloured buffer.
    pub flash_triangles: Range<u32>,
    /// Pads whose hole follows a drill layer's visibility.
    pub gated: Vec<GatedRange>,
    /// Instanced pads whose hole follows a drill layer's visibility.
    pub gated_shapes: Vec<GatedShapeRange>,
    /// World bounds of this layer alone in millimetres, `[0.0; 4]` when empty.
    pub bounds: [f32; 4],
}

/// The whole board as GPU-ready buffers.
#[derive(Debug, Default)]
pub struct Scene {
    /// Capsule instances, ordered by layer.
    pub segments: Vec<SegmentInstance>,
    /// Flash instances, ordered by layer.
    pub shapes: Vec<ShapeInstance>,
    /// Region triangles, ordered by layer, in the draw colour.
    pub triangles: Vec<RegionVertex>,
    /// Outline and macro flash triangles, ordered by layer, in the flash colour.
    pub flash_triangles: Vec<RegionVertex>,
    /// Cut pads and their solid fallbacks, chosen by drill visibility.
    pub gated_triangles: Vec<RegionVertex>,
    /// Instanced cut pads and their solid fallbacks, chosen by drill
    /// visibility.
    pub gated_shapes: Vec<ShapeInstance>,
    /// One entry per layer, in draw order.
    pub layers: Vec<LayerRange>,
    /// Clear-polarity objects that are parsed but not composited yet.
    pub skipped_clear: usize,
    /// Regions whose triangulation failed.
    pub failed_regions: usize,
    /// World bounds in millimetres: `[min_x, min_y, max_x, max_y]`.
    pub bounds: [f32; 4],
}

/// A pour waiting for triangulation.
struct RegionJob {
    /// Outer boundary.
    points: Vec<Point>,
    /// Inner rings: holes and drills that fall inside.
    rings: Vec<Vec<Point>>,
    /// Linear colour.
    colour: [f32; 4],
}

/// Triangles, success and box of one pour.
type JobResult = (bool, Vec<RegionVertex>, Option<[f32; 4]>);

/// Triangulates one pour.
fn run_region(job: &RegionJob) -> JobResult {
    let refs = job.rings.iter().map(Vec::as_slice).collect::<Vec<_>>();
    let mut triangles = Vec::new();
    let mut bounds = None;
    let ok = push_region(&mut triangles, &job.points, &refs, job.colour, &mut bounds);
    (ok, triangles, bounds)
}

/// Triangulates every pour, on as many threads as the machine offers.
///
/// The pours are dealt largest first, round robin, because one board can carry
/// four pours that cost nine seconds each among fourteen hundred that cost
/// nothing; splitting the list by position would put all four on one worker. The
/// results come back in job order, so the scene does not depend on scheduling.
fn triangulate(jobs: &[RegionJob]) -> Vec<JobResult> {
    let workers = std::thread::available_parallelism()
        .map_or(1, std::num::NonZeroUsize::get)
        .min(jobs.len());
    if workers < 2 {
        return jobs.iter().map(run_region).collect();
    }
    let mut order: Vec<usize> = (0..jobs.len()).collect();
    order.sort_by_key(|index| std::cmp::Reverse(jobs[*index].points.len()));
    let lanes: Vec<Vec<usize>> = (0..workers)
        .map(|lane| order.iter().copied().skip(lane).step_by(workers).collect())
        .collect();
    let mut slots: Vec<Option<JobResult>> = (0..jobs.len()).map(|_| None).collect();
    std::thread::scope(|scope| {
        let handles = lanes
            .iter()
            .map(|lane| {
                scope.spawn(move || {
                    lane.iter()
                        .map(|index| (*index, run_region(&jobs[*index])))
                        .collect::<Vec<_>>()
                })
            })
            .collect::<Vec<_>>();
        for handle in handles {
            if let Ok(results) = handle.join() {
                for (index, result) in results {
                    slots[index] = Some(result);
                }
            }
        }
    });
    slots
        .into_iter()
        .map(|slot| slot.unwrap_or((false, Vec::new(), None)))
        .collect()
}

/// Appends the triangulated pours in order and gives each layer its range.
fn assemble_regions(
    scene: &mut Scene,
    jobs: &[RegionJob],
    layer_jobs: &[(u32, u32)],
    bounds: &mut Option<[f32; 4]>,
) {
    if jobs.is_empty() {
        return;
    }
    let results = triangulate(jobs);
    let mut spans: Vec<std::ops::Range<u32>> = Vec::with_capacity(results.len());
    let mut owner = 0usize;
    for (job_index, (ok, triangles, boxed)) in results.into_iter().enumerate() {
        while owner + 1 < layer_jobs.len() && job_index >= layer_jobs[owner].1 as usize {
            owner += 1;
        }
        let start = scene.triangles.len() as u32;
        scene.triangles.extend_from_slice(&triangles);
        spans.push(start..scene.triangles.len() as u32);
        if !ok {
            scene.failed_regions += 1;
        }
        if let Some(boxed) = boxed {
            let current = bounds.get_or_insert(boxed);
            current[0] = current[0].min(boxed[0]);
            current[1] = current[1].min(boxed[1]);
            current[2] = current[2].max(boxed[2]);
            current[3] = current[3].max(boxed[3]);
            if let Some(range) = scene.layers.get_mut(owner) {
                let layer = &mut range.bounds;
                if layer[2] <= layer[0] && layer[3] <= layer[1] {
                    *layer = boxed;
                } else {
                    layer[0] = layer[0].min(boxed[0]);
                    layer[1] = layer[1].min(boxed[1]);
                    layer[2] = layer[2].max(boxed[2]);
                    layer[3] = layer[3].max(boxed[3]);
                }
            }
        }
    }
    let end = scene.triangles.len() as u32;
    for (index, range) in scene.layers.iter_mut().enumerate() {
        let (first, last) = layer_jobs[index];
        range.triangles = if first < last {
            (spans[first as usize].start)..(spans[last as usize - 1].end)
        } else {
            let at = spans.get(first as usize).map_or(end, |span| span.start);
            at..at
        };
    }
}

impl Scene {
    /// Repaints one layer without touching its geometry.
    ///
    /// The colours live in the vertex data, so changing one used to mean a full
    /// `build`: every region triangulated again for a colour the user was still
    /// choosing. Segments and regions follow the draw colour, flashes the flash
    /// colour.
    pub fn recolour(&mut self, layer: usize, flash: [f32; 4], draw: [f32; 4]) {
        let Some(range) = self.layers.get(layer).cloned() else {
            return;
        };
        for segment in
            &mut self.segments[range.segments.start as usize..range.segments.end as usize]
        {
            segment.colour = draw;
        }
        for shape in &mut self.shapes[range.shapes.start as usize..range.shapes.end as usize] {
            shape.colour = flash;
        }
        for triangle in
            &mut self.triangles[range.triangles.start as usize..range.triangles.end as usize]
        {
            triangle.colour = draw;
        }
        for triangle in &mut self.flash_triangles
            [range.flash_triangles.start as usize..range.flash_triangles.end as usize]
        {
            triangle.colour = flash;
        }
        for gated in &range.gated {
            for range in [&gated.cut, &gated.fallback] {
                for triangle in &mut self.gated_triangles[range.start as usize..range.end as usize]
                {
                    triangle.colour = flash;
                }
            }
        }
        for gated in &range.gated_shapes {
            for range in [&gated.cut, &gated.fallback] {
                for shape in &mut self.gated_shapes[range.start as usize..range.end as usize] {
                    shape.colour = flash;
                }
            }
        }
    }

    /// Builds the scene from a board.
    #[must_use]
    pub fn build(board: &Board) -> Self {
        Self::build_with(board, &std::collections::BTreeMap::new())
    }

    /// Builds the scene, leaving out the tools the dock hid.
    ///
    /// Hidden tools are keyed by layer name and D-code: a drill tool is shared
    /// by its whole layer, and the name survives a project reload.
    #[must_use]
    pub fn build_with(
        board: &Board,
        hidden: &std::collections::BTreeMap<String, std::collections::BTreeSet<u32>>,
    ) -> Self {
        let mut scene = Self::default();
        let mut bounds: Option<[f32; 4]> = None;
        // Every drill hit and slot, so a top pad can carry a real hole instead
        // of a disc painted over it. The drill pass draws above the inner
        // copper and below the top copper, so the cut ring shows it.
        let holes = HoleIndex::build(board);
        // The two vectors one flash's hole query fills are kept for the whole
        // walk instead of being allocated per flash.
        let mut hole_query = HoleQuery::default();
        // Pours are triangulated after the sequential walk: they are independent
        // of each other, and on a big board four pours of eighty thousand points
        // cost nine seconds apiece while the rest of the scene costs one.
        let mut jobs: Vec<RegionJob> = Vec::new();
        let mut layer_jobs: Vec<(u32, u32)> = Vec::with_capacity(board.layers.len());

        for layer in &board.layers {
            let first_job = jobs.len() as u32;
            let hidden_codes = hidden.get(&layer.name);
            // A pad and the trace that reaches it are both copper, and the file
            // gives them one colour; the layer keeps two, so they stay apart.
            let flash = linear(layer.colors.flash);
            let draw = linear(layer.colors.draw);
            let mut layer_bounds: Option<[f32; 4]> = None;
            let mut range = LayerRange {
                ty: layer.ty,
                kind: layer.kind(),
                side: layer.side,
                segments: scene.segments.len() as u32..0,
                shapes: scene.shapes.len() as u32..0,
                triangles: 0..0,
                flash_triangles: scene.flash_triangles.len() as u32..0,
                gated: Vec::new(),
                gated_shapes: Vec::new(),
                bounds: [0.0; 4],
            };

            let mut gated_shape_jobs: Vec<GatedShapeJob> = Vec::new();
            for object in &layer.objects {
                if hidden_codes.is_some_and(|codes| codes.contains(&object.aperture)) {
                    continue;
                }
                push_object(
                    &mut scene,
                    &mut range,
                    layer,
                    object,
                    &holes,
                    &mut hole_query,
                    flash,
                    draw,
                    &mut layer_bounds,
                    &mut jobs,
                    &mut gated_shape_jobs,
                );
            }
            flush_gated_shapes(&mut scene, &mut range, gated_shape_jobs);

            if let Some([min_x, min_y, max_x, max_y]) = layer_bounds {
                range.bounds = [min_x, min_y, max_x, max_y];
                grow(&mut bounds, min_x, min_y);
                grow(&mut bounds, max_x, max_y);
            }
            range.segments.end = scene.segments.len() as u32;
            range.shapes.end = scene.shapes.len() as u32;
            layer_jobs.push((first_job, jobs.len() as u32));
            range.flash_triangles.end = scene.flash_triangles.len() as u32;
            scene.layers.push(range);
        }

        assemble_regions(&mut scene, &jobs, &layer_jobs, &mut bounds);
        // An empty scene has no box. The old `[0, 0, 1, 1]` was a placeholder to
        // keep a division from zero, but it read as a one-millimetre board: the
        // fit took it for a real one and the window opened on a thumbnail.
        scene.bounds = bounds.unwrap_or([0.0; 4]);
        scene
    }

    /// Total instance and vertex count.
    #[must_use]
    pub fn primitive_count(&self) -> usize {
        self.segments.len()
            + self.shapes.len()
            + self.triangles.len()
            + self.flash_triangles.len()
            + self.gated_triangles.len()
            + self.gated_shapes.len()
    }

    /// World bounds of the visible layers, in millimetres.
    ///
    /// A fit that used every layer framed hidden reference artwork too and
    /// left the board the operator was editing small and off-centre. An
    /// empty layer has no bounds, and a missing visibility entry follows the
    /// renderer's rule and counts as visible.
    #[must_use]
    pub fn visible_bounds(&self, visible: &[bool]) -> Option<[f32; 4]> {
        let mut bounds: Option<[f32; 4]> = None;
        for (index, layer) in self.layers.iter().enumerate() {
            if !visible.get(index).copied().unwrap_or(true) {
                continue;
            }
            let [min_x, min_y, max_x, max_y] = layer.bounds;
            if max_x <= min_x && max_y <= min_y {
                continue;
            }
            let current = bounds.get_or_insert([min_x, min_y, max_x, max_y]);
            current[0] = current[0].min(min_x);
            current[1] = current[1].min(min_y);
            current[2] = current[2].max(max_x);
            current[3] = current[3].max(max_y);
        }
        bounds
    }
}

/// Adds one object of a layer to the scene, or queues its pour.
#[allow(clippy::too_many_arguments)]
fn push_object<'h>(
    scene: &mut Scene,
    range: &mut LayerRange,
    layer: &Layer,
    object: &etcharion_model::GraphicObject,
    holes: &'h HoleIndex,
    hole_query: &mut HoleQuery<'h>,
    flash: [f32; 4],
    draw: [f32; 4],
    bounds: &mut Option<[f32; 4]>,
    jobs: &mut Vec<RegionJob>,
    gated_shape_jobs: &mut Vec<GatedShapeJob>,
) {
    if object.clear {
        scene.skipped_clear += 1;
        return;
    }
    let points = layer.object_points(object);
    if points.is_empty() {
        return;
    }
    match object.kind {
        ObjectKind::Trace | ObjectKind::Arc => {
            push_polyline(&mut scene.segments, points, object.width, draw, bounds);
        }
        ObjectKind::Polygon => {
            // The ring is stored without a repeated first point.
            let mut closed = points.to_vec();
            if let Some(first) = closed.first().copied() {
                closed.push(first);
            }
            push_polyline(&mut scene.segments, &closed, object.width, draw, bounds);
        }
        ObjectKind::Flash => {
            push_flash_object(
                scene,
                range,
                layer,
                object,
                points[0],
                holes,
                hole_query,
                flash,
                bounds,
                gated_shape_jobs,
            );
        }
        ObjectKind::Region => {
            // A pour carries only the holes its own file describes.
            // The drill layer is drawn above the inner copper, so a
            // drill shows through without being cut out of the pour —
            // which is also how the formats describe it: Gerber, ODB++
            // and IPC-2581 all keep the copper solid and the drills
            // separate. Cutting them cost seconds of triangulation and
            // made a hidden drill layer punch holes in copper that has
            // none.
            let rings = layer
                .object_holes(object)
                .map(<[Point]>::to_vec)
                .collect::<Vec<_>>();
            jobs.push(RegionJob {
                points: points.to_vec(),
                rings,
                colour: draw,
            });
        }
    }
}

/// Cuts the drills out of a flash as triangles and records the solid fallback.
fn push_triangle_cut(
    scene: &mut Scene,
    range: &mut LayerRange,
    point: Point,
    shape: &ApertureShape,
    colour: [f32; 4],
    bounds: &mut Option<[f32; 4]>,
    hits: &[&crate::holes::DrillHole],
) -> bool {
    let cut_start = scene.gated_triangles.len() as u32;
    if !push_cut_flash(
        &mut scene.gated_triangles,
        point,
        shape,
        colour,
        bounds,
        hits,
    ) {
        return false;
    }
    let cut_end = scene.gated_triangles.len() as u32;
    let fallback_start = scene.gated_triangles.len() as u32;
    push_outline_flash(&mut scene.gated_triangles, point, shape, colour, bounds);
    let fallback_end = scene.gated_triangles.len() as u32;
    range.gated.push(GatedRange {
        gate: hits[0].layer,
        cut: cut_start..cut_end,
        fallback: fallback_start..fallback_end,
    });
    true
}

/// Top copper and top mask draw after the drill pass, so their flashes must be
/// cut; everything else is covered by the disc.
fn is_cut_layer(layer: &Layer) -> bool {
    matches!(
        layer.ty,
        etcharion_model::LayerType::Top | etcharion_model::LayerType::SoldermaskTop
    )
}

/// Adds one flash, cutting the drills out of it when it covers a hole.
#[allow(clippy::too_many_arguments)]
fn push_flash_object<'h>(
    scene: &mut Scene,
    range: &mut LayerRange,
    layer: &Layer,
    object: &etcharion_model::GraphicObject,
    point: Point,
    holes: &'h HoleIndex,
    query: &mut HoleQuery<'h>,
    colour: [f32; 4],
    bounds: &mut Option<[f32; 4]>,
    gated_shape_jobs: &mut Vec<GatedShapeJob>,
) {
    let Some(shape) = layer
        .apertures
        .get(&object.aperture)
        .map(|aperture| &aperture.shape)
    else {
        return;
    };
    // A drill under a top pad is cut out of the pad, so the copper reads as a
    // ring. Other copper and mask layers are drawn before the drill pass and
    // are covered by its disc; cutting them would multiply the geometry of a
    // million-object board for no visible gain.
    if is_cut_layer(layer) {
        holes.query_object(layer, object, query);
        if !query.hits.is_empty() {
            let cut = if is_box(shape) {
                cut_flash_shape(shape, point, colour, bounds, &query.hits, gated_shape_jobs)
            } else {
                FlashCut::Triangulate
            };
            match cut {
                FlashCut::Keep => {}
                FlashCut::Handled => return,
                FlashCut::Triangulate => {
                    if push_triangle_cut(scene, range, point, shape, colour, bounds, &query.hits) {
                        return;
                    }
                }
            }
        }
    }
    if is_box(shape) {
        push_flash(&mut scene.shapes, point, shape, colour, bounds);
    } else {
        push_outline_flash(&mut scene.flash_triangles, point, shape, colour, bounds);
    }
}

fn mm(value: i64) -> f32 {
    value as f32 / NM_PER_MM
}

fn grow(bounds: &mut Option<[f32; 4]>, x: f32, y: f32) {
    match bounds {
        Some(current) => {
            current[0] = current[0].min(x);
            current[1] = current[1].min(y);
            current[2] = current[2].max(x);
            current[3] = current[3].max(y);
        }
        None => *bounds = Some([x, y, x, y]),
    }
}

fn push_polyline(
    out: &mut Vec<SegmentInstance>,
    points: &[Point],
    width: etcharion_model::Nm,
    colour: [f32; 4],
    bounds: &mut Option<[f32; 4]>,
) {
    let half_width = (mm(width.get()) * 0.5).max(0.000_5);
    for pair in points.windows(2) {
        let a = [mm(pair[0].x.get()), mm(pair[0].y.get())];
        let b = [mm(pair[1].x.get()), mm(pair[1].y.get())];
        grow(bounds, a[0] - half_width, a[1] - half_width);
        grow(bounds, a[0] + half_width, a[1] + half_width);
        grow(bounds, b[0] - half_width, b[1] - half_width);
        grow(bounds, b[0] + half_width, b[1] + half_width);
        out.push(SegmentInstance {
            a,
            b,
            half_width,
            _pad: 0.0,
            colour,
        });
    }
}

/// True for shapes the rounded-box shader can draw directly.
fn is_box(shape: &ApertureShape) -> bool {
    match shape {
        ApertureShape::Circle { .. }
        | ApertureShape::Obround { .. }
        | ApertureShape::RoundedRectangle { .. } => true,
        // A chamfered or mirrored rectangle is not a rounded box; the outline
        // triangles carry it exactly.
        ApertureShape::Rectangle { corner, mirror, .. } => {
            *corner == etcharion_model::CornerStyle::Square
                && *mirror == etcharion_model::Mirror::None
        }
        _ => false,
    }
}

/// Triangulates every ring of an aperture outline around a flash centre.
fn push_outline_flash(
    triangles: &mut Vec<RegionVertex>,
    centre: Point,
    shape: &ApertureShape,
    colour: [f32; 4],
    bounds: &mut Option<[f32; 4]>,
) {
    let Some(rings) = shape.outline() else {
        return;
    };
    for ring in rings {
        let absolute = ring
            .iter()
            .map(|point| {
                Point::new(
                    etcharion_model::Nm::new(centre.x.get() + point.x.get()),
                    etcharion_model::Nm::new(centre.y.get() + point.y.get()),
                )
            })
            .collect::<Vec<_>>();
        push_polygon_triangles(triangles, &absolute, colour, bounds);
    }
}

fn push_flash(
    out: &mut Vec<ShapeInstance>,
    centre: Point,
    shape: &ApertureShape,
    colour: [f32; 4],
    bounds: &mut Option<[f32; 4]>,
) {
    if let Some(instance) = flash_shape_instance(centre, shape, colour, bounds) {
        out.push(instance);
    }
}

pub(crate) fn push_polygon_triangles(
    out: &mut Vec<RegionVertex>,
    points: &[Point],
    colour: [f32; 4],
    bounds: &mut Option<[f32; 4]>,
) {
    if points.len() < 3 {
        return;
    }
    let mut flat = Vec::with_capacity(points.len() * 2);
    for point in points {
        flat.push(point.x.get() as f64 / f64::from(NM_PER_MM));
        flat.push(point.y.get() as f64 / f64::from(NM_PER_MM));
        grow(bounds, mm(point.x.get()), mm(point.y.get()));
    }
    let Ok(indices) = earcutr::earcut(&flat, &[], 2) else {
        return;
    };
    for index in indices {
        let offset = index * 2;
        let Some(x) = flat.get(offset) else {
            return;
        };
        let Some(y) = flat.get(offset + 1) else {
            return;
        };
        out.push(RegionVertex {
            position: [*x as f32, *y as f32],
            colour,
        });
    }
}

pub(crate) fn push_region(
    out: &mut Vec<RegionVertex>,
    points: &[Point],
    holes: &[&[Point]],
    colour: [f32; 4],
    bounds: &mut Option<[f32; 4]>,
) -> bool {
    if points.len() < 3 {
        return false;
    }

    let mut flat: Vec<f64> = Vec::with_capacity((points.len() + 8) * 2);
    let mut hole_indices = Vec::with_capacity(holes.len());

    for point in points {
        flat.push(point.x.get() as f64 / f64::from(NM_PER_MM));
        flat.push(point.y.get() as f64 / f64::from(NM_PER_MM));
        grow(bounds, mm(point.x.get()), mm(point.y.get()));
    }
    // Crossing hole rings are invalid for the triangulator and leave a wedge
    // or a doubled patch. Two drills can overlap under one pad, so a ring that
    // really crosses a ring already taken is dropped: the drill's own disc
    // covers the opening, and the shared lens is all that is lost. Two holes
    // whose boxes meet without their outlines crossing are both real (a pour's
    // clearance islands do this), so the box is only the fast reject.
    let mut taken: Vec<([f32; 4], &[Point])> = Vec::new();
    for hole in holes {
        if hole.len() < 3 {
            continue;
        }
        let boxed = ring_box(hole);
        if taken
            .iter()
            .any(|(other_box, other)| boxes_meet(other_box, &boxed) && rings_overlap(other, hole))
        {
            continue;
        }
        taken.push((boxed, hole));
        hole_indices.push(flat.len() / 2);
        for point in *hole {
            flat.push(point.x.get() as f64 / f64::from(NM_PER_MM));
            flat.push(point.y.get() as f64 / f64::from(NM_PER_MM));
            grow(bounds, mm(point.x.get()), mm(point.y.get()));
        }
    }

    let Ok(indices) = earcutr::earcut(&flat, &hole_indices, 2) else {
        return false;
    };
    if indices.is_empty() {
        return false;
    }

    for index in indices {
        let offset = index * 2;
        let Some(x) = flat.get(offset) else {
            return false;
        };
        let Some(y) = flat.get(offset + 1) else {
            return false;
        };
        out.push(RegionVertex {
            position: [*x as f32, *y as f32],
            colour,
        });
    }
    true
}

/// Whether two hole rings share any interior area.
///
/// Their boxes may overlap while the rings themselves sit side by side, as the
/// clearance holes cut from a copper pour do; only a crossing edge, an
/// overlapping edge or one ring inside the other makes earcut see a crossing.
fn rings_overlap(a: &[Point], b: &[Point]) -> bool {
    if a.len() == b.len()
        && (a.iter().zip(b).all(|(left, right)| left == right)
            || a.iter()
                .zip(b.iter().rev())
                .all(|(left, right)| left == right))
    {
        return true;
    }
    for first in 0..a.len() {
        let a0 = a[first];
        let a1 = a[(first + 1) % a.len()];
        for second in 0..b.len() {
            let b0 = b[second];
            let b1 = b[(second + 1) % b.len()];
            if segments_cross(a0, a1, b0, b1) {
                return true;
            }
        }
    }
    point_strictly_inside(a[0], b) || point_strictly_inside(b[0], a)
}

fn cross(origin: Point, a: Point, b: Point) -> i128 {
    let ax = i128::from(a.x.get()) - i128::from(origin.x.get());
    let ay = i128::from(a.y.get()) - i128::from(origin.y.get());
    let bx = i128::from(b.x.get()) - i128::from(origin.x.get());
    let by = i128::from(b.y.get()) - i128::from(origin.y.get());
    ax * by - ay * bx
}

/// Whether two segments cross, or overlap end to end along one line.
fn segments_cross(a: Point, b: Point, c: Point, d: Point) -> bool {
    let ab_c = cross(a, b, c);
    let ab_d = cross(a, b, d);
    let cd_a = cross(c, d, a);
    let cd_b = cross(c, d, b);
    let opposite = |left: i128, right: i128| (left > 0 && right < 0) || (left < 0 && right > 0);
    if opposite(ab_c, ab_d) && opposite(cd_a, cd_b) {
        return true;
    }
    if ab_c == 0 && ab_d == 0 {
        let (a_min, a_max) = if (a.x.get() - b.x.get()).abs() >= (a.y.get() - b.y.get()).abs() {
            (a.x.get().min(b.x.get()), a.x.get().max(b.x.get()))
        } else {
            (a.y.get().min(b.y.get()), a.y.get().max(b.y.get()))
        };
        let (c_min, c_max) = if (c.x.get() - d.x.get()).abs() >= (c.y.get() - d.y.get()).abs() {
            (c.x.get().min(d.x.get()), c.x.get().max(d.x.get()))
        } else {
            (c.y.get().min(d.y.get()), c.y.get().max(d.y.get()))
        };
        return a_max.min(c_max) > a_min.max(c_min);
    }
    false
}

/// Whether a point lies strictly inside a ring, not on its edge.
fn point_strictly_inside(point: Point, ring: &[Point]) -> bool {
    let mut inside = false;
    let px = point.x.get() as f64;
    let py = point.y.get() as f64;
    for index in 0..ring.len() {
        let a = ring[index];
        let b = ring[(index + 1) % ring.len()];
        let crosses_edge = {
            let ax = a.x.get() as f64;
            let ay = a.y.get() as f64;
            let bx = b.x.get() as f64;
            let by = b.y.get() as f64;
            let cross = (bx - ax) * (py - ay) - (by - ay) * (px - ax);
            if cross == 0.0
                && px >= ax.min(bx)
                && px <= ax.max(bx)
                && py >= ay.min(by)
                && py <= ay.max(by)
            {
                return false;
            }
            (ay > py) != (by > py)
        };
        if crosses_edge {
            let ax = a.x.get() as f64;
            let ay = a.y.get() as f64;
            let bx = b.x.get() as f64;
            let by = b.y.get() as f64;
            let x = (bx - ax) * (py - ay) / (by - ay) + ax;
            if px < x {
                inside = !inside;
            }
        }
    }
    inside
}

/// The box of a ring, in millimetres.
fn ring_box(ring: &[Point]) -> [f32; 4] {
    let mut boxed = [
        f32::INFINITY,
        f32::INFINITY,
        f32::NEG_INFINITY,
        f32::NEG_INFINITY,
    ];
    for point in ring {
        let (x, y) = (mm(point.x.get()), mm(point.y.get()));
        boxed[0] = boxed[0].min(x);
        boxed[1] = boxed[1].min(y);
        boxed[2] = boxed[2].max(x);
        boxed[3] = boxed[3].max(y);
    }
    boxed
}

/// Whether two boxes share any area.
fn boxes_meet(a: &[f32; 4], b: &[f32; 4]) -> bool {
    a[0] <= b[2] && a[2] >= b[0] && a[1] <= b[3] && a[3] >= b[1]
}

/// Converts an 8-bit layer colour to the floats the renderer stores.
#[must_use]
pub fn linear(colour: [u8; 4]) -> [f32; 4] {
    [
        f32::from(colour[0]) / 255.0,
        f32::from(colour[1]) / 255.0,
        f32::from(colour[2]) / 255.0,
        f32::from(colour[3]) / 255.0,
    ]
}

/// Colour for a layer kind and side.
///
/// The board carries its own two colours per layer; this stays for callers
/// without a board layer at hand, such as the stackup view.
#[must_use]
pub fn layer_colour(kind: LayerKind, side: LayerSide) -> [f32; 4] {
    match kind {
        LayerKind::Copper => match side {
            LayerSide::Top => [0.85, 0.18, 0.14, 1.0],
            LayerSide::Bottom => [0.16, 0.38, 0.88, 1.0],
            LayerSide::Inner => [0.55, 0.50, 0.16, 1.0],
            LayerSide::None => [0.40, 0.70, 0.30, 1.0],
        },
        LayerKind::SolderMask => [0.35, 0.55, 0.30, 0.30],
        LayerKind::Silkscreen => [0.95, 0.95, 0.92, 1.0],
        LayerKind::Paste => [0.75, 0.75, 0.75, 0.55],
        LayerKind::Drill => [0.15, 0.15, 0.15, 1.0],
        LayerKind::Outline => [1.0, 0.85, 0.20, 1.0],
        LayerKind::Mechanical => [0.55, 0.55, 0.60, 1.0],
        LayerKind::Other => [0.60, 0.60, 0.65, 1.0],
    }
}

#[cfg(test)]
#[path = "scene_tests.rs"]
mod tests;
