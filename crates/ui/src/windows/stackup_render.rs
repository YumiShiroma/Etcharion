//! Painting the stackup preview: the section switch, the fanned deck and the
//! cutaway.
//!
//! Both 2.5D views draw from the same cached slabs, which the stackup and the
//! board's own artwork built. The fan slides each row right; the cutaway keeps
//! every plate but the near-right quadrant and fills the removed chunk with the
//! plate's own outline, so the section is the stack cut rather than a screen
//! rectangle. A drill hit whose ring reaches the cut shows the half of its ring
//! the board still has; the foils on the cut face are one line per copper row at
//! that row's elevation, straight from the same slabs.
//!
//! The switches never reach the cache: `Gaps` decides whether the rows' own seam
//! is drawn, `Names` whether the cut face carries the row names, and `2D` hands
//! the pane to the section painter.

use super::StackupView;
use super::stackup_preview::{self, FAN_RIGHT, SlabKind, StackView};
use crate::*;

/// Height of the projected diagram, in points.
const PREVIEW_HEIGHT: f32 = 240.0;

/// Fraction of the plate's width the vertical cut plane takes off.
const CUT_X: f32 = 0.58;

/// Fraction of the plate's plan depth the horizontal cut plane takes off.
const CUT_Y: f32 = 0.42;

/// Width reserved at the diagram's left for the height bar and its labels.
const BAR_SPACE: f32 = 92.0;

/// Width reserved at the diagram's right for the cut face's row names.
const NAME_SPACE: f32 = 88.0;

/// Shortest height bar that is still readable, in points.
const BAR_MIN: f32 = 44.0;

/// Breathing room above and below the diagram, in points.
const BAR_MARGIN: f32 = 24.0;

/// The hole and cutout fill.
const HOLE_FILL: egui::Color32 = egui::Color32::from_rgb(16, 20, 16);

/// The plating around a drill's kept ring on the cut face.
const PLATING: egui::Color32 = egui::Color32::from_rgb(185, 114, 60);

/// The row names beside the cut face.
const NAME_INK: egui::Color32 = egui::Color32::from_gray(150);

/// One point: wide enough that the cut line of every layer reads against the
/// window's dark background on its own.
const EDGE: f32 = 1.0;

/// The diagram's caption, the switches and whichever view they chose.
pub(super) fn preview(
    ui: &mut egui::Ui,
    view: &mut StackupView,
    theme: Theme,
    localizer: &Localizer,
) {
    caption(ui, view);
    controls(ui, theme, view);
    match view.options.mode {
        StackView::Section => super::section::draw(ui, view, localizer),
        StackView::Cutaway | StackView::Exploded => isometric(ui, view),
    }
    footer(ui, view);
}

/// The `PREVIEW` caption; a click still toggles the pair of 2.5D views.
fn caption(ui: &mut egui::Ui, view: &mut StackupView) {
    let caption = ui
        .label(
            egui::RichText::new(view.preview_label.as_str())
                .size(9.0)
                .color(egui::Color32::from_gray(140)),
        )
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    if caption.clicked() {
        view.options.mode = match view.options.mode {
            StackView::Exploded => StackView::Cutaway,
            StackView::Section | StackView::Cutaway => StackView::Exploded,
        };
    }
}

/// The switch row: `2D | 2.5D`, the cutaway pair inside 2.5D, then the toggles.
pub(super) fn controls(ui: &mut egui::Ui, theme: Theme, view: &mut StackupView) {
    let options = &mut view.options;
    let labels = &view.view_labels;
    ui.horizontal(|ui| {
        if chip(
            ui,
            theme,
            options.mode == StackView::Section,
            &labels.section,
        ) {
            options.mode = StackView::Section;
        }
        if chip(
            ui,
            theme,
            options.mode != StackView::Section,
            &labels.projected,
        ) && options.mode == StackView::Section
        {
            options.mode = StackView::Cutaway;
        }
        if options.mode != StackView::Section {
            ui.add_space(6.0);
            if chip(
                ui,
                theme,
                options.mode == StackView::Cutaway,
                &labels.cutaway,
            ) {
                options.mode = StackView::Cutaway;
            }
            if chip(
                ui,
                theme,
                options.mode == StackView::Exploded,
                &labels.exploded,
            ) {
                options.mode = StackView::Exploded;
            }
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if chip(ui, theme, options.names, &labels.names) {
                options.names = !options.names;
            }
            if chip(ui, theme, options.gaps, &labels.gaps) {
                options.gaps = !options.gaps;
            }
            if chip(ui, theme, options.real_heights, &labels.real_heights) {
                options.real_heights = !options.real_heights;
            }
        });
    });
}

/// One chip of the switch row: filled when it is the state the view is in.
fn chip(ui: &mut egui::Ui, theme: Theme, on: bool, label: &str) -> bool {
    crate::widgets::toggle_chip(ui, theme, on, label).clicked()
}

/// The total and the outline, under whichever view was drawn.
fn footer(ui: &mut egui::Ui, view: &StackupView) {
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

/// The isometric diagram, drawn from the cached slabs.
fn isometric(ui: &mut egui::Ui, view: &StackupView) {
    let available = ui.available_width();
    let horizontal = view.plan[0].max(1.0);
    let plan_depth = view.plan[1].max(1.0);
    // The diagram takes the window's width; its height follows that scale so a
    // narrow window does not leave the preview swimming in empty space. The
    // left margin holds the height bar and its labels. The plan is scaled, the
    // stack's screen-point height is added as it stands.
    let names = if view.options.names { NAME_SPACE } else { 0.0 };
    let paper = (available - 16.0 - BAR_SPACE - names).max(40.0);
    let by_width = paper / horizontal;
    let span = drawn(view);
    let natural = plan_depth * by_width + span + BAR_MARGIN;
    let (rect, _) = ui.allocate_exact_size(
        egui::vec2(available, natural.clamp(150.0, PREVIEW_HEIGHT)),
        egui::Sense::hover(),
    );
    let painter = ui.painter_at(rect);
    let room = (rect.height() - BAR_MARGIN - span).max(20.0);
    let scale = by_width.min(room / plan_depth).max(0.001);
    let middle = rect.center().y;
    let centre_x = rect.center().x + BAR_SPACE * 0.5;
    let screen = |point: [f32; 2], down: f32| {
        egui::pos2(
            centre_x + point[0] * scale,
            middle + point[1] * scale + down - span * 0.5,
        )
    };
    match view.options.mode {
        StackView::Exploded => paint_exploded(&painter, view, &screen),
        _ => paint_cutaway(&painter, view, &screen),
    }
    // The bar measures the cut, not the material's projection: a true-scale
    // 0.74 mm rule is too short to read, so it is a separate rule in the left
    // margin, at least [`BAR_MIN`] points tall, with a tick per row boundary.
    let mut ticks: Vec<f32> = view
        .slabs
        .iter()
        .flat_map(|slab| [depth(view, slab), depth(view, slab) + slab.drop])
        .collect();
    ticks.sort_by(f32::total_cmp);
    ticks.dedup_by(|a, b| (*a - *b).abs() < 0.5);
    let height = span.max(BAR_MIN);
    height_bar(
        &painter,
        rect.left() + BAR_SPACE - 12.0,
        middle - height * 0.5,
        height,
        span.max(1.0),
        &ticks,
        &format!("{}\n{}", view.total_label, view.rows_label),
    );
}

/// The depth a slab is drawn at: its elevation, plus the seam if `Gaps` is on.
fn depth(view: &StackupView, slab: &stackup_preview::Slab) -> f32 {
    slab.elevation + if view.options.gaps { slab.offset } else { 0.0 }
}

/// The height the projected stack takes with the current seams.
fn drawn(view: &StackupView) -> f32 {
    if view.options.gaps {
        view.stack
    } else {
        view.lift
    }
}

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
        paint_slab(painter, slab, &row, depth(view, slab), None);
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

/// Draws the cut stack: the near-right quadrant of every plate is removed and
/// the exposed section is the plate's own outline clipped at the two cut lines.
///
/// The section is built from the plate's edge, not from the diagram's bounding
/// box, so it ends on the board's silhouette whatever shape the outline has.
/// One clipped face is drawn per plate, filled with its wall colour, with a
/// foil rule across every copper row and, with `Names` on, the row names beside
/// the cut.
fn paint_cutaway(
    painter: &egui::Painter,
    view: &StackupView,
    screen: &impl Fn([f32; 2], f32) -> egui::Pos2,
) {
    let Some(first) = view.slabs.first() else {
        return;
    };
    let outline: Vec<egui::Pos2> = first
        .bodies
        .iter()
        .flat_map(|body| body.outer.iter())
        .map(|point| screen(*point, 0.0))
        .collect();
    let bounds = outline.iter().fold(egui::Rect::NOTHING, |mut rect, point| {
        rect.extend_with(*point);
        rect
    });
    if !bounds.is_positive() {
        return;
    }
    let cut_x = bounds.left() + bounds.width() * CUT_X;
    let cut_y = bounds.top() + bounds.height() * CUT_Y;

    // Plates first: a drill keeps the half of its ring outside the removed
    // quadrant, which is the half the board still has.
    for slab in view.slabs.iter().rev() {
        paint_slab(
            painter,
            slab,
            screen,
            depth(view, slab),
            Some([cut_x, cut_y]),
        );
    }
    for ring in &view.holes {
        painter.add(egui::Shape::convex_polygon(
            ring.iter().map(|point| screen(*point, 0.0)).collect(),
            HOLE_FILL,
            egui::Stroke::NONE,
        ));
    }

    // One clipped-plate face per body per plate, bottom-up: each is the
    // plate's own outline inside the removed quadrant, lifted to that plate's
    // elevation. The union is the removed chunk and stops on the outlines, so
    // nothing can reach past a board.
    for slab in view.slabs.iter().rev() {
        for body in &slab.bodies {
            let ring: Vec<egui::Pos2> =
                body.outer.iter().map(|point| screen(*point, 0.0)).collect();
            let face = quadrant_piece(&ring, cut_x, cut_y);
            if face.len() < 3 {
                continue;
            }
            let raised: Vec<egui::Pos2> = face
                .iter()
                .map(|point| egui::pos2(point.x, point.y + depth(view, slab)))
                .collect();
            fill_face(painter, &raised, slab.side, slab.edge);
        }
    }
    for slab in view
        .slabs
        .iter()
        .filter(|slab| slab.kind == SlabKind::Copper)
    {
        for body in &slab.bodies {
            let ring: Vec<egui::Pos2> =
                body.outer.iter().map(|point| screen(*point, 0.0)).collect();
            let face = quadrant_piece(&ring, cut_x, cut_y);
            for (from, to, colour) in cut_foils(&face, cut_y, view) {
                painter.line_segment([from, to], egui::Stroke::new(EDGE, colour));
            }
        }
    }
    if view.options.names
        && let Some(face) = first
            .bodies
            .first()
            .map(|body| {
                let ring: Vec<egui::Pos2> =
                    body.outer.iter().map(|point| screen(*point, 0.0)).collect();
                quadrant_piece(&ring, cut_x, cut_y)
            })
            .filter(|face| face.len() >= 3)
    {
        paint_names(painter, &face, cut_y, view);
    }
}

/// One foil line per copper row, across the cut face at the row's elevation.
pub(super) fn cut_foils(
    face: &[egui::Pos2],
    cut_y: f32,
    view: &StackupView,
) -> Vec<(egui::Pos2, egui::Pos2, egui::Color32)> {
    view.slabs
        .iter()
        .filter(|slab| slab.kind == SlabKind::Copper)
        .filter_map(|slab| {
            // The line crosses the face at the foil's own depth into the plate,
            // so the two slanted walls of the cut give it its own width.
            let local = cut_y + slab.drop * 0.5;
            let (left, right) = span_at(face, local)?;
            let y = local + depth(view, slab);
            Some((egui::pos2(left, y), egui::pos2(right, y), slab.inlay))
        })
        .collect()
}

/// The row names beside the cut face, with `Names` on.
///
/// The names are spread over the cut face's own height instead of sitting at
/// each row's elevation: a 35 µm foil is a few points from its neighbour, and
/// two labels there would overlap into one line. The spread keeps every row's
/// name readable and still runs top to bottom in the stackup's order.
fn paint_names(painter: &egui::Painter, face: &[egui::Pos2], cut_y: f32, view: &StackupView) {
    let right = face
        .iter()
        .map(|point| point.x)
        .fold(f32::NEG_INFINITY, f32::max);
    if !right.is_finite() || view.bands.is_empty() {
        return;
    }
    let x = (right + 8.0).min(painter.clip_rect().right() - 4.0);
    let top = cut_y;
    let height = drawn(view).max(1.0);
    let step = height / view.bands.len() as f32;
    for (index, band) in view.bands.iter().enumerate() {
        let y = top + step * (index as f32 + 0.5);
        painter.text(
            egui::pos2(x, y),
            egui::Align2::LEFT_CENTER,
            band.name.as_str(),
            egui::FontId::proportional(9.0),
            NAME_INK,
        );
    }
}

/// Fills one section face, triangulating it so a concave outline's notch does
/// not get bridged by a convex fill, then closes it with its cut line.
fn fill_face(
    painter: &egui::Painter,
    ring: &[egui::Pos2],
    fill: egui::Color32,
    edge: egui::Color32,
) {
    if ring.len() < 3 {
        return;
    }
    let points: Vec<[f32; 2]> = ring.iter().map(|point| [point.x, point.y]).collect();
    let triangles = stackup_preview::triangulate(&points);
    if triangles.is_empty() {
        painter.add(egui::Shape::convex_polygon(
            ring.to_vec(),
            fill,
            egui::Stroke::NONE,
        ));
    } else {
        let mut mesh = egui::Mesh::default();
        for triangle in &triangles {
            let base = mesh.vertices.len() as u32;
            for index in triangle {
                mesh.colored_vertex(ring[*index as usize], fill);
            }
            mesh.add_triangle(base, base + 1, base + 2);
        }
        painter.add(egui::Shape::mesh(mesh));
    }
    painter.add(egui::Shape::closed_line(
        ring.to_vec(),
        egui::Stroke::new(EDGE, edge),
    ));
}

/// The part of a projected plate inside the removed near-right quadrant.
///
/// Clipping the plate's own ring rather than a screen rectangle is what keeps
/// the section on the board: the two straight edges come from the cut lines,
/// the rest is the plate's outline.
pub(super) fn quadrant_piece(ring: &[egui::Pos2], cut_x: f32, cut_y: f32) -> Vec<egui::Pos2> {
    let right = clip_axis(ring, true, cut_x, true);
    clip_axis(&right, false, cut_y, true)
}

/// The part of a projected ring the board keeps: the complement of
/// [`quadrant_piece`], so a drill on the cut shows the half that remains.
pub(super) fn kept_piece(ring: &[egui::Pos2], cut_x: f32, cut_y: f32) -> Vec<egui::Pos2> {
    let left = clip_axis(ring, true, cut_x, false);
    clip_axis(&left, false, cut_y, false)
}

/// Keeps the part of a ring at or past one axis-aligned cut line, or before it.
fn clip_axis(ring: &[egui::Pos2], horizontal: bool, value: f32, above: bool) -> Vec<egui::Pos2> {
    let coord = |point: egui::Pos2| {
        if horizontal { point.x } else { point.y }
    };
    let mut kept = Vec::with_capacity(ring.len() + 2);
    for index in 0..ring.len() {
        let a = ring[index];
        let b = ring[(index + 1) % ring.len()];
        let (a_in, b_in) = ((coord(a) >= value) == above, (coord(b) >= value) == above);
        if a_in {
            kept.push(a);
        }
        if a_in != b_in {
            let t = (value - coord(a)) / (coord(b) - coord(a));
            kept.push(a + (b - a) * t);
        }
    }
    kept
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

/// Draws one solid plate: its side wall, its top face and its drill cuts.
///
/// `clip` is the cutaway's two cut lines: a drill that reaches them keeps only
/// the part of its ring on the board's side.
fn paint_slab(
    painter: &egui::Painter,
    slab: &stackup_preview::Slab,
    screen: &impl Fn([f32; 2], f32) -> egui::Pos2,
    depth: f32,
    clip: Option<[f32; 2]>,
) {
    for (index, body) in slab.bodies.iter().enumerate() {
        paint_wall(painter, body, screen, depth, slab.drop, slab.side);
        // The foot's edge draws the layer's cut line below the wall; the top's
        // edge closes the plate. Both share the material's darker shade.
        ring_edge(painter, &body.outer, screen, depth + slab.drop, slab.edge);
        paint_face(painter, body, screen, depth, slab.top, slab.edge);
        for inlay in slab.inlays.iter().filter(|inlay| inlay.plate == index) {
            paint_face(painter, inlay, screen, depth, slab.inlay, slab.edge);
        }
        // Drills are painted last so their dark rings cut the inlays too.
        for hole in slab.holes.iter().filter(|hole| hole.plate == index) {
            let ring: Vec<egui::Pos2> = hole
                .ring
                .iter()
                .map(|point| screen(*point, depth))
                .collect();
            let ring = match clip {
                Some([cut_x, cut_y]) => kept_piece(&ring, cut_x, cut_y),
                None => ring,
            };
            if ring.len() < 3 {
                continue;
            }
            hole_wall(painter, &ring, slab.drop);
            if clip.is_some() {
                fill_face(painter, &ring, HOLE_FILL, PLATING);
            } else {
                painter.add(egui::Shape::convex_polygon(
                    ring,
                    HOLE_FILL,
                    egui::Stroke::NONE,
                ));
            }
        }
    }
}

/// Builds the wall of one drill cut as a ring of quads.
///
/// The wall is a mesh rather than one convex polygon: the band between the top
/// ring and the foot is not convex, and a convex fill fans across it, leaving
/// spikes outside the hole. The ring is already in screen space at the plate's
/// top face, so the foot is the same ring one drop lower.
fn hole_wall(painter: &egui::Painter, ring: &[egui::Pos2], drop: f32) {
    let mut mesh = egui::Mesh::default();
    for index in 0..ring.len() {
        let a = ring[index];
        let b = ring[(index + 1) % ring.len()];
        let down = egui::vec2(0.0, drop);
        let base = mesh.vertices.len() as u32;
        mesh.colored_vertex(a, HOLE_FILL);
        mesh.colored_vertex(b, HOLE_FILL);
        mesh.colored_vertex(b + down, HOLE_FILL);
        mesh.colored_vertex(a + down, HOLE_FILL);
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
