//! What the artwork itself says about a layer, once the name has had its say.
//!
//! A fabrication shop's suffix is a hint, not a fact. A drill file named
//! `.szdrl` can hold only circular flashes, or it can be a copper plane that
//! happens to be round; a mask can be drawn as openings at pads, or as the
//! whole surface with the openings cut out of it. This pass reads the objects
//! after they are parsed and corrects what the name got wrong: it confirms a
//! drill, tells a profile from a milling path, and inverts a solid mask so the
//! viewer and the DFM see openings as they do for any other board.

use etcharion_geom::boolean::{self, BooleanOp, Compound};
use etcharion_model::{
    ApertureShape, Board, DrillKind, DrillTool, HoleKind, Layer, LayerColors, LayerKind, LayerSide,
    LayerType, Nm, ObjectKind, Plating, Point,
};
use std::collections::HashMap;

/// How close two segment ends must be to join them into one contour.
const JOIN_TOLERANCE: i64 = 5_000;

/// The share of the outline a mask must cover to be read as coverage.
const COVERAGE_SHARE: f64 = 0.85;

/// Smallest opening a mask inversion keeps, in square nanometres.
///
/// A sliver this small is a gap between two tiles of the same coverage, not a
/// pad: one square micrometre is far below any drilled or bonded opening.
const MIN_OPENING_AREA: i128 = 1_000_000;

/// Corrects layer types and mask polarity from the objects, not the names.
///
/// Returns one line per correction, for the loader to print with its summary.
pub(crate) fn apply(board: &mut Board) -> Vec<String> {
    let mut notes = Vec::new();
    infer_untyped_layers(board, &mut notes);
    retype_contours(board, &mut notes);
    for layer in &mut board.layers {
        if layer.kind() == LayerKind::Drill {
            confirm_drill(layer, &mut notes);
        }
    }
    let Some(profile) = profile_ring(board) else {
        detect_unbounded_masks(board, &mut notes);
        return notes;
    };
    let area = boolean::area(&profile) as f64 / 1e12;
    if area <= 0.0 {
        return notes;
    }
    for layer in &mut board.layers {
        match layer.kind() {
            LayerKind::SolderMask => solve_mask(layer, &profile, area, &mut notes),
            LayerKind::Paste => solve_paste(layer, &profile, area, &mut notes),
            _ => {}
        }
    }
    notes
}

/// Gives a layer its inferred type and the default colours of that type.
fn assign_inferred(layer: &mut Layer, ty: LayerType, side: LayerSide, notes: &mut Vec<String>) {
    layer.ty = ty;
    layer.side = side;
    layer.colors = LayerColors::default_for(ty);
    notes.push(format!("content: {} is {}", layer.name, ty));
}

/// Reads the layer roles from the artwork when the file name carries none.
///
/// Exporters that name every file with a serial number still leave evidence in
/// the content: a single closed contour around the board is its profile, the
/// copper stack order appears in a `G04 Layer_Physical_Order=` comment, and a
/// flash layer that repeats copper pad centres with slightly larger apertures
/// is a solder mask while the draw-only layers are silkscreen.
fn infer_untyped_layers(board: &mut Board, notes: &mut Vec<String>) {
    let largest = board
        .layers
        .iter()
        .filter_map(|layer| layer.bounds().map(bbox_area))
        .fold(0.0, f64::max);
    infer_border_layers(board, largest, notes);
    // Mask, paste and silkscreen are inferred only for a set whose copper
    // stack came from the exporter's physical-order markers. Without that
    // proof an untyped drawing is too easily mistaken for a mask or a silk.
    if infer_copper_stack(board, notes) {
        infer_surround_layers(board, notes);
    }
}

/// A plain draw-only rectangle around the whole job is the profile.
fn infer_border_layers(board: &mut Board, largest: f64, notes: &mut Vec<String>) {
    for layer in &mut board.layers {
        if layer.kind() != LayerKind::Other || layer.objects.is_empty() || !all_draws(layer) {
            continue;
        }
        let rings = contours(layer);
        let closed = rings
            .iter()
            .filter(|ring| is_closed(ring))
            .collect::<Vec<_>>();
        let span = layer.bounds().map_or(0.0, bbox_area);
        if closed.len() == 1 && largest > 0.0 && span >= largest * 0.9 {
            assign_inferred(layer, LayerType::Border, LayerSide::None, notes);
        }
    }
}

/// Reads the exporter's physical-order markers into a copper stack; reports
/// whether any were present.
fn infer_copper_stack(board: &mut Board, notes: &mut Vec<String>) -> bool {
    let orders = board
        .layers
        .iter()
        .enumerate()
        .filter_map(|(index, layer)| layer.physical_order.map(|order| (index, order)))
        .collect::<Vec<_>>();
    let Some(lowest) = orders.iter().map(|(_, order)| *order).min() else {
        return false;
    };
    let highest = orders
        .iter()
        .map(|(_, order)| *order)
        .max()
        .unwrap_or(lowest);
    for (index, order) in orders {
        let layer = &board.layers[index];
        let untyped = layer.kind() == LayerKind::Other;
        let named_copper_without_side =
            layer.kind() == LayerKind::Copper && layer.side == LayerSide::None;
        if !untyped && !named_copper_without_side {
            continue;
        }
        let (ty, side) = if order == lowest {
            (LayerType::Top, LayerSide::Top)
        } else if order == highest && highest != lowest {
            (LayerType::Bottom, LayerSide::Bottom)
        } else {
            (LayerType::Internal, LayerSide::Inner)
        };
        assign_inferred(&mut board.layers[index], ty, side, notes);
    }
    true
}

/// Types the untyped mask, paste and silkscreen companions of a known copper
/// stack by their flashes and position around the copper layers.
fn infer_surround_layers(board: &mut Board, notes: &mut Vec<String>) {
    let top_copper = board
        .layers
        .iter()
        .position(|layer| layer.kind() == LayerKind::Copper && layer.side == LayerSide::Top);
    let bottom_copper = board
        .layers
        .iter()
        .position(|layer| layer.kind() == LayerKind::Copper && layer.side == LayerSide::Bottom);
    let top_pads = top_copper
        .map(|index| flash_areas(&board.layers[index]))
        .unwrap_or_default();
    let bottom_pads = bottom_copper
        .map(|index| flash_areas(&board.layers[index]))
        .unwrap_or_default();
    let top_index = top_copper.unwrap_or(usize::MAX);
    let bottom_index = bottom_copper.unwrap_or(0);
    for index in 0..board.layers.len() {
        if board.layers[index].kind() != LayerKind::Other || board.layers[index].objects.is_empty()
        {
            continue;
        }
        let pads = flash_areas(&board.layers[index]);
        let (ty, side) = if pads.is_empty() {
            let side = if index < top_index {
                LayerSide::Top
            } else if index > bottom_index {
                LayerSide::Bottom
            } else {
                LayerSide::Top
            };
            (LayerType::default_for(LayerKind::Silkscreen, side), side)
        } else {
            classify_flash_layer(
                &pads,
                &top_pads,
                &bottom_pads,
                index,
                top_index,
                bottom_index,
            )
        };
        assign_inferred(&mut board.layers[index], ty, side, notes);
    }
}

/// Picks the copper side a flash layer matches and tells a mask opening from
/// paste by whether its apertures are larger than the copper pad.
fn classify_flash_layer(
    pads: &HashMap<(i64, i64), f64>,
    top_pads: &HashMap<(i64, i64), f64>,
    bottom_pads: &HashMap<(i64, i64), f64>,
    index: usize,
    top_index: usize,
    bottom_index: usize,
) -> (LayerType, LayerSide) {
    let top_hits = pads
        .keys()
        .filter(|point| top_pads.contains_key(*point))
        .count();
    let bottom_hits = pads
        .keys()
        .filter(|point| bottom_pads.contains_key(*point))
        .count();
    let side = if top_hits > bottom_hits {
        LayerSide::Top
    } else if bottom_hits > top_hits {
        LayerSide::Bottom
    } else if index < top_index {
        LayerSide::Top
    } else if index > bottom_index {
        LayerSide::Bottom
    } else {
        LayerSide::Top
    };
    let copper_pads = if side == LayerSide::Top {
        top_pads
    } else {
        bottom_pads
    };
    let (mut matched, mut larger) = (0usize, 0usize);
    for (point, area) in pads {
        if let Some(pad_area) = copper_pads.get(point)
            && *area > 0.0
            && *pad_area > 0.0
        {
            matched += 1;
            if *area > *pad_area * 1.02 {
                larger += 1;
            }
        }
    }
    let mask = matched == 0 || larger * 2 >= matched;
    let kind = if mask {
        LayerKind::SolderMask
    } else {
        LayerKind::Paste
    };
    (LayerType::default_for(kind, side), side)
}

/// Flash centres of a layer and the area of the aperture flashed there.
fn flash_areas(layer: &Layer) -> HashMap<(i64, i64), f64> {
    let mut areas = HashMap::new();
    for object in &layer.objects {
        if object.kind != ObjectKind::Flash {
            continue;
        }
        let Some(point) = layer.object_points(object).first().copied() else {
            continue;
        };
        let area = layer
            .apertures
            .get(&object.aperture)
            .map_or(0.0, |aperture| aperture_area(&aperture.shape));
        let entry = areas.entry((point.x.get(), point.y.get())).or_insert(area);
        if area > *entry {
            *entry = area;
        }
    }
    areas
}

/// The approximate area of one aperture, enough to compare a pad with its mask opening.
fn aperture_area(shape: &ApertureShape) -> f64 {
    let mm = |value: etcharion_model::Nm| value.to_mm();
    match shape {
        ApertureShape::Circle { diameter } => {
            let radius = mm(*diameter) * 0.5;
            std::f64::consts::PI * radius * radius
        }
        ApertureShape::Donut { width, .. } => {
            let radius = mm(*width) * 0.5;
            std::f64::consts::PI * radius * radius
        }
        ApertureShape::Thermal { outer, .. } => {
            let radius = mm(*outer) * 0.5;
            std::f64::consts::PI * radius * radius
        }
        ApertureShape::Rectangle { width, height, .. }
        | ApertureShape::RoundedRectangle { width, height, .. }
        | ApertureShape::Obround { width, height, .. } => mm(*width) * mm(*height),
        ApertureShape::Polygon { diameter, .. } => {
            let radius = mm(*diameter) * 0.5;
            std::f64::consts::PI * radius * radius
        }
        _ => 0.0,
    }
}

/// Repairs an outline or mechanical layer the contours contradict.
fn retype_contours(board: &mut Board, notes: &mut Vec<String>) {
    let has_outline = board
        .layers
        .iter()
        .any(|layer| layer.kind() == LayerKind::Outline);
    let largest = board
        .layers
        .iter()
        .filter_map(|layer| layer.bounds().map(bbox_area))
        .fold(0.0, f64::max);
    for layer in &mut board.layers {
        let kind = layer.kind();
        if !matches!(kind, LayerKind::Outline | LayerKind::Mechanical) || !all_draws(layer) {
            continue;
        }
        let rings = contours(layer);
        let closed: Vec<&Vec<Point>> = rings.iter().filter(|ring| is_closed(ring)).collect();
        if closed.is_empty() {
            continue;
        }
        // One contour around the others is a profile with cutouts; separate
        // loops are the milling path of several boards — unless the name says
        // board outline outright, where separate contours are a panel of
        // boards. A route-like `rout` name stays ambiguous and is demoted.
        if kind == LayerKind::Outline && closed.len() > 1 && !one_contains_all(&closed) {
            if LayerType::looks_like_border(&layer.name) {
                continue;
            }
            layer.ty = LayerType::default_for(LayerKind::Mechanical, LayerSide::None);
            layer.side = LayerSide::None;
            notes.push(format!(
                "content: {} is {} separate closed contours, a route rather than the profile",
                layer.name,
                closed.len()
            ));
        } else if kind == LayerKind::Mechanical && closed.len() == 1 && !has_outline {
            let span = layer.bounds().map_or(0.0, bbox_area);
            if span >= largest * 0.9 {
                layer.ty = LayerType::Border;
                layer.side = LayerSide::None;
                notes.push(format!(
                    "content: {} is one closed contour and the widest drawing, so it is the profile",
                    layer.name
                ));
            }
        }
    }
}

/// Keeps a Gerber drill only when every object is a round flash.
///
/// An Excellon layer carries its own tool table; a Gerber that the name calls
/// drill has to prove it: a copper layer made of round pads is not a drill and
/// must stay artwork.
fn confirm_drill(layer: &mut Layer, notes: &mut Vec<String>) {
    if !layer.drill_tools.is_empty() {
        return;
    }
    if !round_flashes_only(layer) {
        layer.ty = LayerType::Graphic;
        layer.side = LayerSide::None;
        notes.push(format!(
            "content: {} is named as a drill but draws artwork, so it stays a graphic layer",
            layer.name
        ));
        return;
    }
    for code in layer.apertures.keys().copied().collect::<Vec<_>>() {
        layer.drill_tools.insert(
            code,
            DrillTool {
                plating: Plating::Unknown,
                kind: DrillKind::Drill,
                hole: HoleKind::Unknown,
            },
        );
    }
    if let Some(diameter) = layer
        .apertures
        .values()
        .next()
        .and_then(|aperture| aperture_diameter(&aperture.shape))
    {
        notes.push(format!(
            "content: {} is a drill, {} round flashes, {:.3} mm",
            layer.name,
            layer.objects.len(),
            diameter.to_mm()
        ));
    }
}

/// Whether every object is a flash whose aperture is a circle.
fn round_flashes_only(layer: &Layer) -> bool {
    !layer.objects.is_empty()
        && layer.objects.iter().all(|object| {
            object.kind == ObjectKind::Flash
                && layer
                    .apertures
                    .get(&object.aperture)
                    .is_some_and(|aperture| matches!(aperture.shape, ApertureShape::Circle { .. }))
        })
}

/// The diameter of an aperture that has one.
fn aperture_diameter(shape: &ApertureShape) -> Option<Nm> {
    match shape {
        ApertureShape::Circle { diameter } => Some(*diameter),
        _ => None,
    }
}

/// Reads a mask as openings, or inverts it when it covers the outline.
fn solve_mask(layer: &mut Layer, profile: &[Point], profile_area: f64, notes: &mut Vec<String>) {
    let Some(ratio) = coverage_ratio(layer, profile, profile_area) else {
        return;
    };
    if ratio < COVERAGE_SHARE {
        notes.push(format!(
            "content: {} is a mask drawn as openings ({:.0}% of the outline)",
            layer.name,
            ratio * 100.0
        ));
        return;
    }
    let Some(mut complement) = complement(layer, profile) else {
        return;
    };
    complement.retain(|compound| compound_area(compound) >= MIN_OPENING_AREA);
    notes.push(format!(
        "content: {} is mask coverage ({:.0}% of the outline); inverted to {} openings",
        layer.name,
        ratio * 100.0,
        complement.len()
    ));
    *layer = rebuilt(layer, complement);
}

/// A paste layer that is a solid fill is a mask, not a stencil.
fn solve_paste(layer: &mut Layer, profile: &[Point], profile_area: f64, notes: &mut Vec<String>) {
    let Some(ratio) = coverage_ratio(layer, profile, profile_area) else {
        return;
    };
    if ratio < COVERAGE_SHARE {
        return;
    }
    let side = layer.side;
    layer.ty = LayerType::default_for(LayerKind::SolderMask, side);
    notes.push(format!(
        "content: {} is named as paste but fills {:.0}% of the outline; read as mask coverage",
        layer.name,
        ratio * 100.0
    ));
    solve_mask(layer, profile, profile_area, notes);
}

/// The share of the outline a layer's objects cover.
fn coverage_ratio(layer: &Layer, profile: &[Point], profile_area: f64) -> Option<f64> {
    let rings = coverage_rings(layer)?;
    let inside = boolean::boolean(&[profile.to_vec()], &rings, BooleanOp::Intersect).ok()?;
    Some(compound_area_slice(&inside) / profile_area)
}

/// The part of the outline the layer leaves uncovered.
fn complement(layer: &Layer, profile: &[Point]) -> Option<Vec<Compound>> {
    let rings = coverage_rings(layer)?;
    boolean::boolean(&[profile.to_vec()], &rings, BooleanOp::Subtract).ok()
}

/// The objects as closed rings ready for a boolean.
fn coverage_rings(layer: &Layer) -> Option<Vec<Vec<Point>>> {
    if layer.objects.iter().any(|object| object.clear) {
        return None;
    }
    let mut rings = Vec::new();
    for object in &layer.objects {
        match object.kind {
            ObjectKind::Region => {
                rings.push(layer.object_points(object).to_vec());
                rings.extend(layer.object_holes(object).map(|holes| holes.to_vec()));
            }
            ObjectKind::Flash => {
                let Some(at) = layer.object_points(object).first().copied() else {
                    continue;
                };
                if let Some(shape) = layer.apertures.get(&object.aperture)
                    && let Some(ring) = flash_ring(&shape.shape, at)
                {
                    rings.push(ring);
                }
            }
            ObjectKind::Trace | ObjectKind::Arc => {
                let points = layer.object_points(object);
                if points.len() >= 2
                    && let Ok(stroked) = boolean::stroke(points, object.width)
                {
                    for Compound { outer, holes } in stroked {
                        rings.push(outer);
                        rings.extend(holes);
                    }
                }
            }
            _ => {}
        }
    }
    Some(rings)
}

/// A filled ring for one flashed aperture.
fn flash_ring(shape: &ApertureShape, at: Point) -> Option<Vec<Point>> {
    match shape {
        ApertureShape::Circle { diameter } => Some(circle_ring(at, diameter.get())),
        ApertureShape::Rectangle { width, height, .. }
        | ApertureShape::RoundedRectangle { width, height, .. }
        | ApertureShape::Obround { width, height, .. } => {
            Some(rect_ring(at, width.get(), height.get()))
        }
        ApertureShape::Outline { points } => Some(
            points
                .iter()
                .map(|point| {
                    Point::new(
                        Nm::new(at.x.get() + point.x.get()),
                        Nm::new(at.y.get() + point.y.get()),
                    )
                })
                .collect(),
        ),
        _ => None,
    }
}

/// A circle as a polygon, fine enough for an area comparison.
fn circle_ring(centre: Point, diameter: i64) -> Vec<Point> {
    let radius = diameter as f64 / 2.0;
    (0..48)
        .map(|step| {
            let angle = std::f64::consts::TAU * f64::from(step) / 48.0;
            Point::new(
                Nm::new((centre.x.get() as f64 + radius * angle.cos()).round() as i64),
                Nm::new((centre.y.get() as f64 + radius * angle.sin()).round() as i64),
            )
        })
        .collect()
}

/// An axis-aligned rectangle around a centre.
fn rect_ring(centre: Point, width: i64, height: i64) -> Vec<Point> {
    let (x, y) = (centre.x.get(), centre.y.get());
    let (half_w, half_h) = (width / 2, height / 2);
    vec![
        Point::new(Nm::new(x - half_w), Nm::new(y - half_h)),
        Point::new(Nm::new(x + half_w), Nm::new(y - half_h)),
        Point::new(Nm::new(x + half_w), Nm::new(y + half_h)),
        Point::new(Nm::new(x - half_w), Nm::new(y + half_h)),
    ]
}

/// The largest closed contour of the outline layers, in board coordinates.
fn profile_ring(board: &Board) -> Option<Vec<Point>> {
    board
        .layers
        .iter()
        .filter(|layer| layer.kind() == LayerKind::Outline)
        .flat_map(contours)
        .filter(|ring| is_closed(ring))
        .max_by(|left, right| {
            span_area(points_bounds(left)).total_cmp(&span_area(points_bounds(right)))
        })
}

/// The closed contours of every draw in a layer.
fn contours(layer: &Layer) -> Vec<Vec<Point>> {
    let mut edges: Vec<(Point, Point)> = Vec::new();
    for object in &layer.objects {
        if !matches!(object.kind, ObjectKind::Trace | ObjectKind::Arc) {
            continue;
        }
        let points = layer.object_points(object);
        for pair in points.windows(2) {
            edges.push((pair[0], pair[1]));
        }
    }
    let mut rings = Vec::new();
    while let Some((start, end)) = edges.pop() {
        let mut chain = vec![start, end];
        loop {
            let tail = *chain.last().unwrap_or(&start);
            if near(tail, chain[0]) {
                break;
            }
            let Some(index) = edges
                .iter()
                .position(|(a, b)| near(*a, tail) || near(*b, tail))
            else {
                break;
            };
            let (a, b) = edges.remove(index);
            chain.push(if near(a, tail) { b } else { a });
        }
        rings.push(chain);
    }
    rings
}

/// Whether a chained contour closes on itself.
fn is_closed(ring: &[Point]) -> bool {
    ring.len() >= 4 && near(ring[0], *ring.last().unwrap_or(&ring[0]))
}

/// Whether one closed contour surrounds all the others.
fn one_contains_all(rings: &[&Vec<Point>]) -> bool {
    rings.iter().any(|outer| {
        let (ox0, oy0, ox1, oy1) = points_extents(outer);
        rings.iter().all(|inner| {
            let (x0, y0, x1, y1) = points_extents(inner);
            x0 >= ox0 && y0 >= oy0 && x1 <= ox1 && y1 <= oy1
        })
    })
}

/// Whether a layer holds draws only: no flash, region or polygon.
fn all_draws(layer: &Layer) -> bool {
    !layer.objects.is_empty()
        && layer
            .objects
            .iter()
            .all(|object| matches!(object.kind, ObjectKind::Trace | ObjectKind::Arc))
}

/// Whether two points are the same joint within the join tolerance.
fn near(a: Point, b: Point) -> bool {
    (a.x.get() - b.x.get()).abs() <= JOIN_TOLERANCE
        && (a.y.get() - b.y.get()).abs() <= JOIN_TOLERANCE
}

/// A box around a ring, as `(min x, min y, max x, max y)` in nanometres.
fn points_extents(points: &[Point]) -> (f64, f64, f64, f64) {
    let (mut min_x, mut max_x) = (i64::MAX, i64::MIN);
    let (mut min_y, mut max_y) = (i64::MAX, i64::MIN);
    for point in points {
        min_x = min_x.min(point.x.get());
        max_x = max_x.max(point.x.get());
        min_y = min_y.min(point.y.get());
        max_y = max_y.max(point.y.get());
    }
    (min_x as f64, min_y as f64, max_x as f64, max_y as f64)
}

/// A box around a ring, as `(width, height)` in nanometres.
fn points_bounds(points: &[Point]) -> (f64, f64) {
    let (min_x, min_y, max_x, max_y) = points_extents(points);
    (max_x - min_x, max_y - min_y)
}

/// The product of a box's sides.
fn span_area((width, height): (f64, f64)) -> f64 {
    width * height
}

/// The product of a bounding box's sides.
fn bbox_area(bounds: etcharion_model::BBox) -> f64 {
    bounds.width().get() as f64 * bounds.height().get() as f64
}

/// The area of one compound minus its holes, in square nanometres.
fn compound_area(compound: &Compound) -> i128 {
    boolean::area(&compound.outer)
        - compound
            .holes
            .iter()
            .map(|hole| boolean::area(hole))
            .sum::<i128>()
}

/// The total area of a set of compounds.
fn compound_area_slice(compounds: &[Compound]) -> f64 {
    compounds.iter().map(compound_area).sum::<i128>() as f64 / 1e12
}

/// A mask layer rebuilt from the inverted compounds.
fn rebuilt(source: &Layer, compounds: Vec<Compound>) -> Layer {
    let mut layer = Layer::with_type(source.name.clone(), source.ty, source.side);
    layer.colors = source.colors;
    layer.polarity = source.polarity;
    layer.attributes = source.attributes.clone();
    layer.physical_order = source.physical_order;
    for Compound { outer, holes } in compounds {
        let holes: Vec<&[Point]> = holes.iter().map(Vec::as_slice).collect();
        layer.add_object(ObjectKind::Region, 0, Nm::ZERO, &outer, &holes);
    }
    layer
}

/// Reports a mask that covers its own box when no outline can bound an inversion.
fn detect_unbounded_masks(board: &Board, notes: &mut Vec<String>) {
    for layer in &board.layers {
        if layer.kind() != LayerKind::SolderMask && layer.kind() != LayerKind::Paste {
            continue;
        }
        let Some(bounds) = layer.bounds() else {
            continue;
        };
        let box_area =
            span_area((bounds.width().get() as f64, bounds.height().get() as f64)) / 1e12;
        let Some(rings) = coverage_rings(layer) else {
            continue;
        };
        let Ok(union) = boolean::boolean(&rings, &[], BooleanOp::Union) else {
            continue;
        };
        let share = compound_area_slice(&union) / box_area;
        if share >= COVERAGE_SHARE {
            notes.push(format!(
                "content: {} looks like {} coverage ({:.0}% of its box) but there is no outline to invert against; left as drawn",
                layer.name,
                if layer.kind() == LayerKind::SolderMask {
                    "mask"
                } else {
                    "paste"
                },
                share * 100.0
            ));
        }
    }
}
