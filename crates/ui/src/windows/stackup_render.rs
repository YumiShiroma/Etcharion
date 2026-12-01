//! Painting the stackup preview: the section switch, the sheared cut block.
//!
//! Both 2.5D views draw from the same cached slabs, which the stackup and the
//! board's own artwork built. The plan is the mockup's shallow parallelepiped:
//! the board's x stays horizontal and its y shears right by `0.54` and down by
//! `0.36` per millimetre. The cut takes the near-right quadrant off every plate,
//! so both cut faces expose the stack's own rows; each copper row draws one foil
//! line on each face at its own depth, and a drill on the cut shows the plating
//! of the part the board keeps. Holes elsewhere stay ellipses on the top face
//! with a short side wall.
//!
//! `Exploded` keeps the same construction and adds the fixed separation per row;
//! `Cutaway` shows the tight block unless `Gaps` is on. `Names` writes a row
//! name beside its foil line only where two lines are far enough apart; a name
//! that would collide is skipped rather than stacked into an unreadable column.

use super::StackupView;
use super::stackup_preview::{self, Cut, SHEAR, SlabKind, StackView};
use super::zoom::{self, Fitted};
use crate::*;

/// Height of the projected pane, in points.
const PREVIEW_HEIGHT: f32 = 340.0;

/// Margin the fitted body leaves on every side of the pane, in points.
pub(super) const MARGIN: f32 = 40.0;

/// Height of the short side wall of a small-via mark, in points.
const MARK_WALL: f32 = 4.0;

/// Smallest distance between two row names on the cut face, in points.
pub(super) const NAME_GAP: f32 = 11.0;

/// The pane's background, darker than the window so the block reads as a cut.
const PAPER: egui::Color32 = egui::Color32::from_rgb(13, 13, 16);

/// Shortest screen width of a small-via mark or cut hole, in points.
///
/// A 0.3 mm hit is under a point at the pane's scale; the floor keeps the
/// diagram's own subject visible without moving the hole's centre.
const MIN_MARK: [f32; 2] = [6.0, 3.5];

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
    let labels = &view.view_labels;
    let transform = &mut view.transform;
    let options = &mut view.options;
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
            // The 2.5D pane is the only one that zooms, so its fit chip and its
            // readout appear with it; the 2D section keeps the row it had.
            if options.mode != StackView::Section {
                ui.add_space(6.0);
                if chip(ui, theme, transform.is_fit(), &labels.fit) {
                    transform.reset();
                }
                ui.label(
                    egui::RichText::new(format!("{:.1}×", transform.factor()))
                        .size(9.5)
                        .color(egui::Color32::from_gray(150)),
                );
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

/// The projected diagram, drawn from the cached slabs.
fn isometric(ui: &mut egui::Ui, view: &mut StackupView) {
    let width = ui.available_width();
    let (rect, response) = ui.allocate_exact_size(
        egui::vec2(width, PREVIEW_HEIGHT),
        egui::Sense::click_and_drag(),
    );
    let exploded = view.options.mode == StackView::Exploded;
    let stack = drawn(view, exploded);
    let scale = fit(rect, view.plan, stack, MARGIN);
    let ox = rect.center().x;
    let oy = rect.center().y - stack * 0.5;
    // The body the fit left its margin around: the sheared plan plus the
    // stack's own height, in fitted points. The zoom scales it and the pan
    // clamp measures a quarter of it; no slab is rebuilt either way.
    let body = egui::Rect::from_min_size(
        egui::pos2(ox, oy),
        egui::vec2(view.plan[0] * scale, view.plan[1] * scale + stack),
    );
    let fitted = Fitted { pane: rect, body };
    gestures(ui, &response, view, fitted);
    let transform = view.transform;
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 8.0, PAPER);

    // The fitted origin and scale, moved through the transform: `zoom_about`
    // scales about the pane's centre, so an origin with a scale carries the
    // whole projection and the depths stay in points scaled by the same zoom.
    let zoom = transform.factor();
    let origin = transform.map(rect.center(), egui::pos2(ox, oy));
    let scale = scale * zoom;
    let screen = |point: [f32; 2], down: f32| {
        egui::pos2(
            origin.x + point[0] * scale,
            origin.y + point[1] * scale + down * zoom,
        )
    };
    let cut = screen_cut(view.cut, origin.x, origin.y, scale);

    // Plates first, bottom-up, so the wall of each row covers the top of the
    // one below it. The near-right quadrant is dropped from every plate.
    for slab in view.slabs.iter().rev() {
        paint_slab(
            &painter,
            slab,
            &screen,
            depth(view, slab, exploded),
            Some(&cut),
            zoom,
        );
    }
    paint_marks(&painter, &view.holes, &screen);
    paint_cut_faces(&painter, view, &screen, &cut, exploded, zoom);
    if view.options.names {
        paint_names(&painter, view, &screen, &cut, exploded, zoom);
    }
}

/// Applies the pane's one effect this frame, and shows the grab hand.
///
/// The wheel, the pinch and the drag are read together and resolved once, the
/// same rule the board canvas uses: a touchpad pinch arrives beside a small
/// drag, and panning with both is the diagram jumping away from the pointer.
fn gestures(ui: &egui::Ui, response: &egui::Response, view: &mut StackupView, fitted: Fitted) {
    let (pinch, wheel) = ui
        .ctx()
        .input(|input| (input.zoom_delta(), input.smooth_scroll_delta.y));
    let held = response.dragged_by(egui::PointerButton::Primary)
        || response.dragged_by(egui::PointerButton::Middle);
    let pointer = zoom::Pointer {
        over: ui.rect_contains_pointer(fitted.pane),
        at: response.hover_pos().unwrap_or_else(|| fitted.pane.center()),
        pinch,
        wheel,
        drag: held.then(|| response.drag_delta()),
        double: response.double_clicked(),
    };
    if let Some(effect) = zoom::resolve(view.options.mode, pointer) {
        view.transform.apply(fitted, effect);
    }
    if response.dragged() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
    } else if pointer.over {
        ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
    }
}

/// The depth a slab is drawn at: its elevation, plus the seam when the view is
/// exploded or `Gaps` is on.
fn depth(view: &StackupView, slab: &stackup_preview::Slab, exploded: bool) -> f32 {
    slab.elevation
        + if exploded || view.options.gaps {
            slab.offset
        } else {
            0.0
        }
}

/// The screen height the projected stack takes with the current separation.
fn drawn(view: &StackupView, exploded: bool) -> f32 {
    if exploded || view.options.gaps {
        view.stack
    } else {
        view.lift
    }
}

/// The scale that fits the sheared plan and its stack into `pane`.
///
/// The plan is scaled to leave [`MARGIN`] on every side, and the stack's own
/// points are added after that scale, so the thickness does not shrink with a
/// large board. Whichever of the two dimensions runs out first decides.
pub(super) fn fit(pane: egui::Rect, plan: [f32; 2], stack: f32, margin: f32) -> f32 {
    let across = (pane.width() - margin * 2.0).max(1.0);
    let down = (pane.height() - margin * 2.0 - stack).max(1.0);
    (across / plan[0].max(1e-3))
        .min(down / plan[1].max(1e-3))
        .max(1e-3)
}

/// Maps the cut planes from projected millimetres to screen points.
fn screen_cut(cut: Cut, ox: f32, oy: f32, scale: f32) -> Cut {
    Cut {
        x: ox - SHEAR * oy + scale * cut.x,
        y: oy + scale * cut.y,
    }
}

/// Fills the removed quadrant per body per plate, then draws both cut faces.
///
/// Clipping the plate's own ring rather than a screen rectangle is what keeps
/// the cut on the board: the two straight edges come from the cut planes, the
/// rest is the plate's outline.
fn paint_cut_faces(
    painter: &egui::Painter,
    view: &StackupView,
    screen: &impl Fn([f32; 2], f32) -> egui::Pos2,
    cut: &Cut,
    exploded: bool,
    zoom: f32,
) {
    for slab in view.slabs.iter().rev() {
        for body in &slab.bodies {
            let ring: Vec<egui::Pos2> =
                body.outer.iter().map(|point| screen(*point, 0.0)).collect();
            let face = quadrant_piece(&ring, cut);
            if face.len() < 3 {
                continue;
            }
            let raised: Vec<egui::Pos2> = face
                .iter()
                .map(|point| egui::pos2(point.x, point.y + depth(view, slab, exploded)))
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
            let face = quadrant_piece(&ring, cut);
            for (from, to, colour) in cut_foils(&face, cut, view, exploded, zoom) {
                painter.line_segment([from, to], egui::Stroke::new(EDGE, colour));
            }
        }
    }
}

/// One foil line per copper row on each of the two cut faces.
///
/// The lines sit at the row's own depth, halfway through its slab, so the cut
/// reads as a stack of copper rather than a ruler. Each line is shifted down by
/// that depth from the cut line it follows; `zoom` scales the shift, because
/// the depths are fitted points and the cut lines have already been scaled.
pub(super) fn cut_foils(
    face: &[egui::Pos2],
    cut: &Cut,
    view: &StackupView,
    exploded: bool,
    zoom: f32,
) -> Vec<(egui::Pos2, egui::Pos2, egui::Color32)> {
    let horizontal = edge_on_horizontal(face, cut.y);
    let slanted = edge_on_slant(face, cut);
    let mut lines = Vec::new();
    for slab in view
        .slabs
        .iter()
        .filter(|slab| slab.kind == SlabKind::Copper)
    {
        let shift = (depth(view, slab, exploded) + slab.drop * 0.5) * zoom;
        if let Some((left, right)) = horizontal {
            lines.push((
                egui::pos2(left, cut.y + shift),
                egui::pos2(right, cut.y + shift),
                slab.top,
            ));
        }
        if let Some((from, to)) = slanted {
            lines.push((
                egui::pos2(from.x, from.y + shift),
                egui::pos2(to.x, to.y + shift),
                slab.top,
            ));
        }
    }
    lines
}

/// The x range of the face's edge lying on the horizontal cut line.
fn edge_on_horizontal(face: &[egui::Pos2], y: f32) -> Option<(f32, f32)> {
    let mut left = f32::INFINITY;
    let mut right = f32::NEG_INFINITY;
    for index in 0..face.len() {
        let a = face[index];
        let b = face[(index + 1) % face.len()];
        if (a.y - y).abs() > 0.6 || (b.y - y).abs() > 0.6 {
            continue;
        }
        left = left.min(a.x).min(b.x);
        right = right.max(a.x).max(b.x);
    }
    (right > left).then_some((left, right))
}

/// The two ends of the face's edge lying on the slanted board-x cut line.
fn edge_on_slant(face: &[egui::Pos2], cut: &Cut) -> Option<(egui::Pos2, egui::Pos2)> {
    let mut low: Option<egui::Pos2> = None;
    let mut high: Option<egui::Pos2> = None;
    for index in 0..face.len() {
        let a = face[index];
        let b = face[(index + 1) % face.len()];
        if (a.x - SHEAR * a.y - cut.x).abs() > 0.6 || (b.x - SHEAR * b.y - cut.x).abs() > 0.6 {
            continue;
        }
        for point in [a, b] {
            if low.is_none_or(|kept| point.y < kept.y) {
                low = Some(point);
            }
            if high.is_none_or(|kept| point.y > kept.y) {
                high = Some(point);
            }
        }
    }
    match (low, high) {
        (Some(from), Some(to)) if (to.y - from.y).abs() > 0.5 => Some((from, to)),
        _ => None,
    }
}

/// The row names that fit on the cut face, with `Names` on.
///
/// A name sits beside its foil line at the line's own depth. A 35 µm foil is a
/// few points from its neighbour, so two names would overlap into one line;
/// the later one is skipped rather than allowed to collide. `zoom` scales the
/// depth with the drawing, so a zoomed pane has room for the names it omitted.
pub(super) fn name_marks(
    view: &StackupView,
    cut_y: f32,
    exploded: bool,
    zoom: f32,
) -> Vec<(f32, &str)> {
    let mut marks = Vec::new();
    let mut last = f32::NEG_INFINITY;
    for (slab, band) in view.slabs.iter().zip(&view.bands) {
        if slab.kind != SlabKind::Copper {
            continue;
        }
        let y = cut_y + (depth(view, slab, exploded) + slab.drop * 0.5) * zoom;
        if y - last < NAME_GAP {
            continue;
        }
        marks.push((y, band.name.as_str()));
        last = y;
    }
    marks
}

/// Draws the names beside the cut face.
fn paint_names(
    painter: &egui::Painter,
    view: &StackupView,
    screen: &impl Fn([f32; 2], f32) -> egui::Pos2,
    cut: &Cut,
    exploded: bool,
    zoom: f32,
) {
    let right = view.slabs.first().map_or(f32::NEG_INFINITY, |slab| {
        slab.bodies
            .iter()
            .filter_map(|body| {
                let ring: Vec<egui::Pos2> =
                    body.outer.iter().map(|point| screen(*point, 0.0)).collect();
                edge_on_horizontal(&quadrant_piece(&ring, cut), cut.y).map(|(_, right)| right)
            })
            .fold(f32::NEG_INFINITY, f32::max)
    });
    if !right.is_finite() {
        return;
    }
    let x = (right + 8.0).min(painter.clip_rect().right() - 4.0);
    for (y, name) in name_marks(view, cut.y, exploded, zoom) {
        painter.text(
            egui::pos2(x, y),
            egui::Align2::LEFT_CENTER,
            name,
            egui::FontId::proportional(9.0),
            NAME_INK,
        );
    }
}

/// The part of a projected plate inside the removed near-right quadrant.
///
/// Clipping the plate's own ring rather than a screen rectangle is what keeps
/// the section on the board: the two straight edges come from the cut planes,
/// the rest is the plate's outline.
pub(super) fn quadrant_piece(ring: &[egui::Pos2], cut: &Cut) -> Vec<egui::Pos2> {
    let removed = clip_line(ring, [1.0, -SHEAR], cut.x, true);
    clip_line(&removed, [0.0, 1.0], cut.y, true)
}

/// The parts of a projected ring the board keeps: everything outside the
/// removed quadrant, as one piece left of the x cut and one below the y cut.
pub(super) fn kept_pieces(ring: &[egui::Pos2], cut: &Cut) -> Vec<Vec<egui::Pos2>> {
    let left = clip_line(ring, [1.0, -SHEAR], cut.x, false);
    let below = clip_line(
        &clip_line(ring, [1.0, -SHEAR], cut.x, true),
        [0.0, 1.0],
        cut.y,
        false,
    );
    [left, below]
        .into_iter()
        .filter(|piece| piece.len() >= 3)
        .collect()
}

/// Reports whether a point lies in the removed near-right quadrant, counting
/// the cut lines themselves.
#[cfg(test)]
pub(super) fn removed(point: egui::Pos2, cut: &Cut) -> bool {
    point.x - SHEAR * point.y >= cut.x - 0.05 && point.y >= cut.y - 0.05
}

/// Reports whether a point is strictly inside the removed quadrant, away from
/// the cut lines, so a boundary point of a kept piece is not counted.
#[cfg(test)]
pub(super) fn inside(point: egui::Pos2, cut: &Cut) -> bool {
    point.x - SHEAR * point.y > cut.x + 0.05 && point.y > cut.y + 0.05
}

/// Keeps the part of a ring on one side of a line `normal · p = offset`.
fn clip_line(ring: &[egui::Pos2], normal: [f32; 2], offset: f32, above: bool) -> Vec<egui::Pos2> {
    let value = |point: egui::Pos2| normal[0] * point.x + normal[1] * point.y;
    let mut kept = Vec::with_capacity(ring.len() + 2);
    for index in 0..ring.len() {
        let a = ring[index];
        let b = ring[(index + 1) % ring.len()];
        let (a_in, b_in) = ((value(a) >= offset) == above, (value(b) >= offset) == above);
        if a_in {
            kept.push(a);
        }
        if a_in != b_in {
            let t = (offset - value(a)) / (value(b) - value(a));
            kept.push(a + (b - a) * t);
        }
    }
    kept
}

/// Draws the short wall and the top of a small-via mark on the top face.
fn paint_marks(
    painter: &egui::Painter,
    rings: &[Vec<[f32; 2]>],
    screen: &impl Fn([f32; 2], f32) -> egui::Pos2,
) {
    for ring in rings {
        let top = visible_ring(
            &ring
                .iter()
                .map(|point| screen(*point, 0.0))
                .collect::<Vec<_>>(),
        );
        let foot: Vec<egui::Pos2> = top
            .iter()
            .map(|point| *point + egui::vec2(0.0, MARK_WALL))
            .collect();
        ring_wall(painter, &top, &foot);
        painter.add(egui::Shape::convex_polygon(
            top,
            HOLE_FILL,
            egui::Stroke::new(EDGE, PLATING),
        ));
    }
}

/// Grows a ring about its centre until it is at least [`MIN_MARK`] across.
///
/// The hole's real size is kept when it is already bigger; only the hits too
/// small to draw are enlarged, so the section and the top face still show where
/// a drill is.
fn visible_ring(ring: &[egui::Pos2]) -> Vec<egui::Pos2> {
    let bounds = ring.iter().fold(egui::Rect::NOTHING, |mut rect, point| {
        rect.extend_with(*point);
        rect
    });
    if !bounds.is_positive() {
        return ring.to_vec();
    }
    let factor = (MIN_MARK[0] / bounds.width())
        .max(MIN_MARK[1] / bounds.height())
        .max(1.0);
    let centre = bounds.center();
    ring.iter()
        .map(|point| centre + (*point - centre) * factor)
        .collect()
}

/// Builds the wall of one drill cut as a ring of quads.
///
/// The wall is a mesh rather than one convex polygon: the band between the top
/// ring and the foot is not convex, and a convex fill fans across it, leaving
/// spikes outside the hole.
fn ring_wall(painter: &egui::Painter, top: &[egui::Pos2], foot: &[egui::Pos2]) {
    if top.len() != foot.len() || top.len() < 3 {
        return;
    }
    let mut mesh = egui::Mesh::default();
    for index in 0..top.len() {
        let next = (index + 1) % top.len();
        let base = mesh.vertices.len() as u32;
        mesh.colored_vertex(top[index], HOLE_FILL);
        mesh.colored_vertex(top[next], HOLE_FILL);
        mesh.colored_vertex(foot[next], HOLE_FILL);
        mesh.colored_vertex(foot[index], HOLE_FILL);
        mesh.add_triangle(base, base + 1, base + 2);
        mesh.add_triangle(base, base + 2, base + 3);
    }
    painter.add(egui::Shape::mesh(mesh));
}

/// The horizontal span of a convex ring at `y`.
#[cfg(test)]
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

/// Draws one solid plate: its side wall, its top face and its drill cuts.
///
/// `cut` is the cutaway's two planes: a drill that reaches them keeps only the
/// parts of its ring outside the removed quadrant.
fn paint_slab(
    painter: &egui::Painter,
    slab: &stackup_preview::Slab,
    screen: &impl Fn([f32; 2], f32) -> egui::Pos2,
    depth: f32,
    cut: Option<&Cut>,
    zoom: f32,
) {
    for (index, body) in slab.bodies.iter().enumerate() {
        paint_wall(painter, body, screen, depth, slab.drop, slab.side);
        // The foot's edge draws the layer's cut line below the wall; the top's
        // edge closes the plate. Both share the material's darker shade.
        ring_edge(painter, &body.outer, screen, depth + slab.drop, slab.edge);
        paint_face(painter, body, screen, depth, slab.top, slab.edge);
        for inlay in slab.inlays.iter().filter(|inlay| inlay.plate == index) {
            paint_artwork(painter, slab, body, inlay, screen, depth);
        }
        // Drills are painted last so their dark rings cut the inlays too.
        for hole in slab.holes.iter().filter(|hole| hole.plate == index) {
            let ring: Vec<egui::Pos2> = hole
                .ring
                .iter()
                .map(|point| screen(*point, depth))
                .collect();
            let ring = visible_ring(&ring);
            let pieces = match cut {
                Some(cut) => kept_pieces(&ring, cut),
                None => vec![ring],
            };
            for piece in pieces {
                // The wall is geometry: its depth follows the plate through
                // the zoom, where a mark's own wall stays a screen constant.
                hole_wall(painter, &piece, slab.drop * zoom);
                if cut.is_some() {
                    fill_face(painter, &piece, HOLE_FILL, PLATING);
                } else {
                    painter.add(egui::Shape::convex_polygon(
                        piece,
                        HOLE_FILL,
                        egui::Stroke::NONE,
                    ));
                }
            }
        }
    }
}

/// Builds the wall of one drill cut as a ring of quads.
fn hole_wall(painter: &egui::Painter, ring: &[egui::Pos2], drop: f32) {
    let foot: Vec<egui::Pos2> = ring
        .iter()
        .map(|point| *point + egui::vec2(0.0, drop))
        .collect();
    ring_wall(painter, ring, &foot);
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

/// Lays one silhouette on a plate: a copper row's artwork as texture, a skin as
/// a shape of its own.
fn paint_artwork(
    painter: &egui::Painter,
    slab: &stackup_preview::Slab,
    body: &stackup_preview::Face,
    face: &stackup_preview::Face,
    screen: &impl Fn([f32; 2], f32) -> egui::Pos2,
    depth: f32,
) {
    if slab.kind == SlabKind::Copper {
        paint_overlay(painter, body, face, screen, depth, slab.inlay);
    } else {
        paint_face(painter, face, screen, depth, slab.inlay, slab.edge);
    }
}

/// Paints a copper row's artwork over its own face in one flat tone.
///
/// The face under it is already copper, so the artwork is texture on that layer
/// rather than a second material: one colour, its stored holes ignored, no cut
/// line, and clipped to the plate's screen box so a trace that runs past the edge
/// cannot paint the paper. That is what keeps a dense plane reading as copper.
fn paint_overlay(
    painter: &egui::Painter,
    body: &stackup_preview::Face,
    face: &stackup_preview::Face,
    screen: &impl Fn([f32; 2], f32) -> egui::Pos2,
    depth: f32,
    fill: egui::Color32,
) {
    let plate = body
        .outer
        .iter()
        .fold(egui::Rect::NOTHING, |mut rect, point| {
            rect.extend_with(screen(*point, depth));
            rect
        });
    if !plate.is_positive() {
        return;
    }
    let painter = &painter.with_clip_rect(painter.clip_rect().intersect(plate));
    let point = |index: u32| screen(face.outer[index as usize], depth);
    if face.triangles.is_empty() {
        painter.add(egui::Shape::convex_polygon(
            face.outer
                .iter()
                .map(|point| screen(*point, depth))
                .collect(),
            fill,
            egui::Stroke::NONE,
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
