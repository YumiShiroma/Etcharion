//! Painting the stackup diagram: the fanned deck and the cutaway section.
//!
//! Both views draw from the same cached slabs. The fan slides each row right
//! while the explosion keeps the depth stride; the cutaway clips every plate
//! to the screen-space complement of the near-right quadrant and fills the
//! exposed section with a laminate face and one copper rule per copper row.

use super::StackupView;
use super::stackup_preview::{self, FAN_RIGHT, StackView};
use crate::*;

/// Height of the preview diagram, in points.
const PREVIEW_HEIGHT: f32 = 240.0;

/// The isometric diagram, drawn from the cached slabs.
pub(super) fn preview(ui: &mut egui::Ui, view: &mut StackupView) {
    let caption = ui
        .label(
            egui::RichText::new(view.preview_label.as_str())
                .size(9.0)
                .color(egui::Color32::from_gray(140)),
        )
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    if caption.clicked() {
        view.mode = match view.mode {
            StackView::Cutaway => StackView::Exploded,
            StackView::Exploded => StackView::Cutaway,
        };
    }

    let available = ui.available_width();
    let horizontal = view.plan[0].max(1.0);
    let depth = view.plan[1].max(1.0);
    // The diagram takes the window's width; its height follows that scale so a
    // narrow window does not leave the preview swimming in empty space. The
    // left margin holds the height bar and its labels. The plan is scaled, the
    // stack's screen-point height is added as it stands.
    let paper = (available - 16.0 - BAR_SPACE).max(40.0);
    let by_width = paper / horizontal;
    let natural = depth * by_width + view.stack + BAR_MARGIN;
    let (rect, _) = ui.allocate_exact_size(
        egui::vec2(available, natural.clamp(150.0, PREVIEW_HEIGHT)),
        egui::Sense::hover(),
    );
    let painter = ui.painter_at(rect);
    let room = (rect.height() - BAR_MARGIN - view.stack).max(20.0);
    let scale = by_width.min(room / depth).max(0.001);
    let middle = rect.center().y;
    let centre_x = rect.center().x + BAR_SPACE * 0.5;
    let screen = |point: [f32; 2], down: f32| {
        egui::pos2(
            centre_x + point[0] * scale,
            middle + point[1] * scale + down - view.stack * 0.5,
        )
    };
    match view.mode {
        StackView::Exploded => paint_exploded(&painter, view, &screen),
        StackView::Cutaway => paint_cutaway(&painter, view, rect, &screen),
    }
    // The bar measures the cut, not the material's projection: a true-scale
    // 0.74 mm rule is too short to read, so it is a separate rule in the left
    // margin, at least [`BAR_MIN`] points tall, with a tick per row boundary.
    let mut ticks: Vec<f32> = view
        .slabs
        .iter()
        .flat_map(|slab| [slab.elevation, slab.elevation + slab.drop])
        .collect();
    ticks.sort_by(f32::total_cmp);
    ticks.dedup_by(|a, b| (*a - *b).abs() < 0.5);
    let span = view.stack.max(1.0);
    let height = span.max(BAR_MIN);
    height_bar(
        &painter,
        rect.left() + BAR_SPACE - 12.0,
        middle - height * 0.5,
        height,
        span,
        &ticks,
        &format!("{}\n{}", view.total_label, view.rows_label),
    );

    ui.horizontal(|ui| {
        ui.label(
            egui::RichText::new(view.total_label.as_str())
                .size(9.0)
                .color(egui::Color32::from_gray(150)),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(
                egui::RichText::new(view.outline_label.as_str())
                    .size(9.0)
                    .color(egui::Color32::from_gray(150)),
            );
        });
    });
}

/// Fraction of the plate's width the vertical cut plane takes off.
const CUT_X: f32 = 0.58;

/// Fraction of the stack's height the horizontal cut plane takes off.
const CUT_Y: f32 = 0.42;

/// Draws the fanned deck: every row slides right and into the depth as it
/// descends, so the top face of each layer clears the one above it.
fn paint_exploded(
    painter: &egui::Painter,
    view: &StackupView,
    screen: &impl Fn([f32; 2], f32) -> egui::Pos2,
) {
    let rows = view.slabs.len();
    for (index, slab) in view.slabs.iter().enumerate().rev() {
        let shift = fan_offset(index, rows);
        let row = |point: [f32; 2], down: f32| screen(point, down) + shift;
        paint_slab(painter, slab, &row);
    }
    let shift = fan_offset(0, rows);
    for ring in &view.holes {
        painter.add(egui::Shape::convex_polygon(
            ring.iter()
                .map(|point| screen(*point, 0.0) + shift)
                .collect(),
            HOLE_FILL,
            egui::Stroke::NONE,
        ));
    }
}

/// The screen shift of one fanned row: right as the row descends, with the
/// horizontal spread centred on the diagram. The depth stagger is the
/// explosion's own twelve-point gap, so the fan keeps the stack's honest
/// height.
pub(super) fn fan_offset(index: usize, rows: usize) -> egui::Vec2 {
    let middle = rows.saturating_sub(1) as f32 * 0.5;
    egui::vec2(FAN_RIGHT * (index as f32 - middle), 0.0)
}

/// Draws the cut stack: the near-right quadrant is clipped away, and the
/// exposed section is filled wall by wall with a copper line per copper row.
fn paint_cutaway(
    painter: &egui::Painter,
    view: &StackupView,
    rect: egui::Rect,
    screen: &impl Fn([f32; 2], f32) -> egui::Pos2,
) {
    let Some(first) = view.slabs.first() else {
        return;
    };
    let bounds = projected_bounds(&first.body, screen);
    let top = bounds.top();
    let bottom = bounds.bottom() + view.stack;
    let cut_x = bounds.left() + bounds.width() * CUT_X;
    let cut_y = top + (bottom - top) * CUT_Y;
    let cut = egui::pos2(cut_x, cut_y);
    let keep_top = egui::Rect::from_min_max(rect.min, egui::pos2(rect.max.x, cut_y));
    let keep_left =
        egui::Rect::from_min_max(egui::pos2(rect.min.x, cut_y), egui::pos2(cut_x, rect.max.y));
    let removed = egui::Rect::from_min_max(cut, rect.max);

    // The section is the plate's silhouette swept through the stack, filled
    // as a laminate wall; one copper rule per copper row marks the foils.
    let hull = silhouette(&first.body, screen, view.stack);
    let face = painter.with_clip_rect(removed);
    face.add(egui::Shape::convex_polygon(
        hull.clone(),
        first.side,
        egui::Stroke::new(EDGE, first.edge),
    ));
    let centre = plan_centre(&first.body.outer);
    for slab in view
        .slabs
        .iter()
        .filter(|slab| slab.kind == stackup_preview::SlabKind::Copper)
    {
        let y = screen(centre, slab.elevation).y;
        if y < cut_y {
            continue;
        }
        if let Some((left, right)) = span_at(&hull, y) {
            let left = left.max(cut_x);
            if right > left {
                face.line_segment(
                    [egui::pos2(left, y), egui::pos2(right, y)],
                    egui::Stroke::new(EDGE, slab.inlay),
                );
            }
        }
    }

    // The plates keep everything but the near-right quadrant. Two disjoint
    // clip rectangles cover the remaining L without painting the seam twice.
    for slab in view.slabs.iter().rev() {
        paint_slab(&painter.with_clip_rect(keep_top), slab, screen);
        paint_slab(&painter.with_clip_rect(keep_left), slab, screen);
    }
    for ring in &view.holes {
        for clip in [keep_top, keep_left] {
            painter
                .with_clip_rect(clip)
                .add(egui::Shape::convex_polygon(
                    ring.iter().map(|point| screen(*point, 0.0)).collect(),
                    HOLE_FILL,
                    egui::Stroke::NONE,
                ));
        }
    }
    cut_edge(painter, cut, bounds.right(), bottom, first.edge);
}

/// The screen bounds of one plate at its top face.
fn projected_bounds(
    face: &stackup_preview::Face,
    screen: &impl Fn([f32; 2], f32) -> egui::Pos2,
) -> egui::Rect {
    let mut rect = egui::Rect::NOTHING;
    for point in &face.outer {
        rect.extend_with(screen(*point, 0.0));
    }
    rect
}

/// The convex outline of the plate swept through the stack.
fn silhouette(
    face: &stackup_preview::Face,
    screen: &impl Fn([f32; 2], f32) -> egui::Pos2,
    span: f32,
) -> Vec<egui::Pos2> {
    let mut points = Vec::with_capacity(face.outer.len() * 2);
    for point in &face.outer {
        points.push(screen(*point, 0.0));
        points.push(screen(*point, span));
    }
    convex_hull(points)
}

/// The plan centre of a projected ring.
fn plan_centre(ring: &[[f32; 2]]) -> [f32; 2] {
    let sum = ring.iter().fold([0.0_f32; 2], |sum, point| {
        [sum[0] + point[0], sum[1] + point[1]]
    });
    [sum[0] / ring.len() as f32, sum[1] / ring.len() as f32]
}

/// Andrew's monotone chain, enough for the projection of a board outline.
fn convex_hull(mut points: Vec<egui::Pos2>) -> Vec<egui::Pos2> {
    points.sort_by(|a, b| a.x.total_cmp(&b.x).then(a.y.total_cmp(&b.y)));
    points.dedup_by(|a, b| (*a - *b).length_sq() < 0.01);
    if points.len() < 3 {
        return points;
    }
    let cross = |a: egui::Pos2, b: egui::Pos2, c: egui::Pos2| {
        (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x)
    };
    let mut lower: Vec<egui::Pos2> = Vec::new();
    for point in &points {
        while lower.len() >= 2
            && cross(lower[lower.len() - 2], lower[lower.len() - 1], *point) <= 0.0
        {
            lower.pop();
        }
        lower.push(*point);
    }
    let mut upper: Vec<egui::Pos2> = Vec::new();
    for point in points.iter().rev() {
        while upper.len() >= 2
            && cross(upper[upper.len() - 2], upper[upper.len() - 1], *point) <= 0.0
        {
            upper.pop();
        }
        upper.push(*point);
    }
    lower.pop();
    upper.pop();
    lower.extend(upper);
    lower
}

/// The horizontal span of a convex ring at `y`.
pub(super) fn span_at(hull: &[egui::Pos2], y: f32) -> Option<(f32, f32)> {
    let mut left = f32::INFINITY;
    let mut right = f32::NEG_INFINITY;
    for index in 0..hull.len() {
        let a = hull[index];
        let b = hull[(index + 1) % hull.len()];
        if (a.y <= y) == (b.y <= y) || (b.y - a.y).abs() < f32::EPSILON {
            continue;
        }
        let t = (y - a.y) / (b.y - a.y);
        let x = a.x + (b.x - a.x) * t;
        left = left.min(x);
        right = right.max(x);
    }
    (right > left).then_some((left, right))
}

/// Draws the two screen-space cut lines that bound the removed quadrant.
fn cut_edge(
    painter: &egui::Painter,
    cut: egui::Pos2,
    right: f32,
    bottom: f32,
    colour: egui::Color32,
) {
    let stroke = egui::Stroke::new(EDGE, colour);
    painter.line_segment([cut, egui::pos2(cut.x, bottom)], stroke);
    painter.line_segment([cut, egui::pos2(right, cut.y)], stroke);
}

/// Width reserved at the diagram's left for the height bar and its labels.
const BAR_SPACE: f32 = 92.0;

/// Shortest height bar that is still readable, in points.
const BAR_MIN: f32 = 44.0;

/// Breathing room above and below the diagram, in points.
const BAR_MARGIN: f32 = 24.0;

/// Draws the stack's height ruler in the left margin.
///
/// `span` is the diagram's own stack height and `height` is the rule's height:
/// the two differ when the projection is shorter than [`BAR_MIN`], and the tick
/// positions stay proportional in that shorter rule. The total millimetres and
/// the row count sit beside the top of the rule.
fn height_bar(
    painter: &egui::Painter,
    x: f32,
    top: f32,
    height: f32,
    span: f32,
    ticks: &[f32],
    label: &str,
) {
    let colour = egui::Color32::from_rgb(150, 158, 150);
    let rule = egui::Stroke::new(1.0, colour);
    let bottom = top + height;
    painter.line_segment([egui::pos2(x, top), egui::pos2(x, bottom)], rule);
    let mapped = |depth: f32| top + (depth / span).clamp(0.0, 1.0) * height;
    for depth in ticks {
        let y = mapped(*depth);
        painter.line_segment([egui::pos2(x - 5.0, y), egui::pos2(x + 3.0, y)], rule);
    }
    painter.text(
        egui::pos2(x - 10.0, top - 2.0),
        egui::Align2::RIGHT_TOP,
        label,
        egui::FontId::proportional(10.5),
        colour,
    );
}

/// The hole and cutout fill.
const HOLE_FILL: egui::Color32 = egui::Color32::from_rgb(16, 20, 16);

/// One point: wide enough that the cut line of every layer reads against the
/// window's dark background on its own.
const EDGE: f32 = 1.0;

/// Draws one solid plate: its side wall, its top face and its drill cuts.
fn paint_slab(
    painter: &egui::Painter,
    slab: &stackup_preview::Slab,
    screen: &impl Fn([f32; 2], f32) -> egui::Pos2,
) {
    paint_wall(
        painter,
        &slab.body,
        screen,
        slab.elevation,
        slab.drop,
        slab.side,
    );
    // The foot's edge draws the layer's cut line below the wall; the top's edge
    // closes the plate. Both share the material's darker shade.
    ring_edge(
        painter,
        &slab.body.outer,
        screen,
        slab.elevation + slab.drop,
        slab.edge,
    );
    paint_face(
        painter,
        &slab.body,
        screen,
        slab.elevation,
        slab.top,
        slab.edge,
    );
    for inlay in &slab.inlays {
        paint_face(
            painter,
            inlay,
            screen,
            slab.elevation,
            slab.inlay,
            slab.edge,
        );
    }
    // Drills are painted last so their dark rings cut the inlays too.
    for hole in &slab.holes {
        hole_wall(painter, &hole.ring, screen, slab.elevation, slab.drop);
        painter.add(egui::Shape::convex_polygon(
            hole.ring
                .iter()
                .map(|point| screen(*point, slab.elevation))
                .collect(),
            HOLE_FILL,
            egui::Stroke::NONE,
        ));
    }
}

/// Builds the wall of one drill cut as a ring of quads.
///
/// The wall is a mesh rather than one 24-point convex polygon: the band between
/// the top ring and the foot is not convex, and a convex fill fans across it,
/// leaving spikes outside the hole.
fn hole_wall(
    painter: &egui::Painter,
    ring: &[[f32; 2]],
    screen: &impl Fn([f32; 2], f32) -> egui::Pos2,
    depth: f32,
    drop: f32,
) {
    let mut mesh = egui::Mesh::default();
    for index in 0..ring.len() {
        let a = ring[index];
        let b = ring[(index + 1) % ring.len()];
        let base = mesh.vertices.len() as u32;
        mesh.colored_vertex(screen(a, depth), HOLE_FILL);
        mesh.colored_vertex(screen(b, depth), HOLE_FILL);
        mesh.colored_vertex(screen(b, depth + drop), HOLE_FILL);
        mesh.colored_vertex(screen(a, depth + drop), HOLE_FILL);
        mesh.add_triangle(base, base + 1, base + 2);
        mesh.add_triangle(base, base + 2, base + 3);
    }
    painter.add(egui::Shape::mesh(mesh));
}

/// Fills the wall quads between a plate's top edge and its foot.
fn paint_wall(
    painter: &egui::Painter,
    face: &stackup_preview::Face,
    screen: &impl Fn([f32; 2], f32) -> egui::Pos2,
    depth: f32,
    drop: f32,
    fill: egui::Color32,
) {
    for (a, b) in &face.walls {
        let a = face.outer[*a as usize];
        let b = face.outer[*b as usize];
        painter.add(egui::Shape::convex_polygon(
            vec![
                screen(a, depth),
                screen(b, depth),
                screen(b, depth + drop),
                screen(a, depth + drop),
            ],
            fill,
            egui::Stroke::NONE,
        ));
    }
}

/// Fills one silhouette and cuts its stored holes out of the fill.
fn paint_face(
    painter: &egui::Painter,
    face: &stackup_preview::Face,
    screen: &impl Fn([f32; 2], f32) -> egui::Pos2,
    depth: f32,
    fill: egui::Color32,
    edge: egui::Color32,
) {
    let point = |index: u32| {
        let point = face.outer[index as usize];
        screen(point, depth)
    };
    if face.triangles.is_empty() {
        painter.add(egui::Shape::convex_polygon(
            face.outer
                .iter()
                .map(|point| screen(*point, depth))
                .collect(),
            fill,
            egui::Stroke::new(EDGE, edge),
        ));
        return;
    }
    let mut mesh = egui::Mesh::default();
    for triangle in &face.triangles {
        let base = mesh.vertices.len() as u32;
        for index in triangle {
            mesh.colored_vertex(point(*index), fill);
        }
        mesh.add_triangle(base, base + 1, base + 2);
    }
    painter.add(egui::Shape::mesh(mesh));
    ring_edge(painter, &face.outer, screen, depth, edge);
    for hole in &face.holes {
        painter.add(egui::Shape::convex_polygon(
            hole.iter().map(|point| screen(*point, depth)).collect(),
            HOLE_FILL,
            egui::Stroke::NONE,
        ));
        ring_edge(painter, hole, screen, depth, edge);
    }
}

/// Draws a one-point closed line around a ring at `depth`.
fn ring_edge(
    painter: &egui::Painter,
    ring: &[[f32; 2]],
    screen: &impl Fn([f32; 2], f32) -> egui::Pos2,
    depth: f32,
    edge: egui::Color32,
) {
    if ring.len() < 2 {
        return;
    }
    painter.add(egui::Shape::closed_line(
        ring.iter().map(|point| screen(*point, depth)).collect(),
        egui::Stroke::new(EDGE, edge),
    ));
}
