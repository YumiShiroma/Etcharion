//! Shaded marks for the objects a finding compared and for the selection.
//!
//! The board pass carries lines, not translucent areas, so a selection used to
//! be a hairline box around the object: on a pour the box sat on copper of the
//! same hue and read as nothing. These marks are egui shapes painted over the
//! board and under the panels: a thick accent rim and a light tint of the
//! object itself, at a size measured in points rather than millimetres.
//!
//! The finding query is display-time and read-only. It walks the pick index
//! around the site, keeps the copper whose outline is actually near it, and
//! gives up quietly when the report is older than the board: a stale finding
//! must not reach into geometry it never measured.

use crate::view::View;
use crate::*;
use etcharion_model::{Board, LayerKind, Nm, ObjectKind, Point};
use etcharion_render::{Hit, PickIndex};

/// The contour an object is outlined by, shared with the overlay in `canvas`.
#[path = "outline.rs"]
pub(crate) mod outline;

/// Longest radius searched around a site, in nanometres.
const MAX_RADIUS_NM: i64 = 1_000_000;
/// Shortest radius: a site sits on the objects it names, so this is a guard.
const MIN_RADIUS_NM: i64 = 1_000;
/// Objects one finding may mark on the board.
const MAX_MARKS: usize = 64;
/// Objects the finding card lists before "and N more".
pub(crate) const CARD_OBJECTS: usize = 5;

/// One copper object near a finding's site.
#[derive(Clone, Debug)]
pub(crate) struct NearbyObject {
    /// Layer and object in the board.
    pub(crate) hit: Hit,
    /// What kind of copper it is.
    pub(crate) kind: ObjectKind,
    /// D-code of a flash, zero elsewhere.
    pub(crate) aperture: u32,
    /// Stroke width of a trace or arc, in nanometres.
    pub(crate) width_nm: i64,
    /// Geometry bounds in absolute nanometres: min x, min y, max x, max y.
    pub(crate) bounds_nm: [i64; 4],
    /// The net the artwork names, when the object carries an `.N` attribute.
    pub(crate) net: Option<String>,
}

/// The objects found near a site, and how many there were in total.
#[derive(Default)]
pub(crate) struct NearbyObjects {
    /// The first few, capped by the caller.
    pub(crate) objects: Vec<NearbyObject>,
    /// Every object that matched, including the ones left off the list.
    pub(crate) total: usize,
}

/// The site a finding is focused on, with the fallback the arrows use.
pub(crate) fn focus_site(finding: &etcharion_dfm::Finding, index: usize) -> etcharion_dfm::Site {
    finding
        .sites
        .get(index)
        .or_else(|| finding.sites.first())
        .cloned()
        .unwrap_or(etcharion_dfm::Site {
            position_nm: finding.position_nm,
            measured_nm: finding.measured_nm,
            a_nm: None,
            b_nm: None,
        })
}

/// How far from the site a compared object may lie.
///
/// A finding's limit is a distance between two pieces of copper, so it is the
/// natural radius: a 0.02 mm miss looks at a 0.02 mm neighbourhood and not at
/// the whole board. The cap keeps a coarse profile from flooding the view.
pub(crate) fn radius_nm(finding: &etcharion_dfm::Finding) -> i64 {
    finding.limit_nm.clamp(MIN_RADIUS_NM, MAX_RADIUS_NM)
}

/// The points a site names: the position itself and both ends of the pair.
fn anchors(site: &etcharion_dfm::Site) -> Vec<[i64; 2]> {
    let mut points = vec![site.position_nm];
    for point in [site.a_nm, site.b_nm].into_iter().flatten() {
        if !points.contains(&point) {
            points.push(point);
        }
    }
    points
}

/// Every copper object on the finding's layer within its radius of a site.
///
/// The graph is built by the caller; this function only reads it. `visible`
/// is the layer column, so a hidden finding layer yields nothing and the card
/// can say why instead of drawing an empty board.
pub(crate) fn nearby_objects(
    index: &PickIndex,
    board: &Board,
    finding: &etcharion_dfm::Finding,
    site: &etcharion_dfm::Site,
    visible: &[bool],
    limit: usize,
) -> NearbyObjects {
    let Some(finding_layer) = layer_index(board, finding) else {
        return NearbyObjects::default();
    };
    let radius = radius_nm(finding);
    let anchors = anchors(site);
    let mut seen = std::collections::BTreeSet::new();
    let mut result = NearbyObjects::default();
    for anchor in &anchors {
        let low = Point::new(Nm::new(anchor[0] - radius), Nm::new(anchor[1] - radius));
        let high = Point::new(Nm::new(anchor[0] + radius), Nm::new(anchor[1] + radius));
        for hit in index.query(board, low, high, visible, None, MAX_MARKS * 8) {
            if !seen.insert((hit.layer, hit.object)) {
                continue;
            }
            if hit.layer != finding_layer {
                continue;
            }
            let Some(layer) = board.layers.get(hit.layer) else {
                continue;
            };
            if layer.kind() != LayerKind::Copper
                || !visible.get(hit.layer).copied().unwrap_or(false)
            {
                continue;
            }
            let Some(object) = layer.objects.get(hit.object) else {
                continue;
            };
            if !matches!(
                object.kind,
                ObjectKind::Trace
                    | ObjectKind::Arc
                    | ObjectKind::Region
                    | ObjectKind::Flash
                    | ObjectKind::Polygon
            ) {
                continue;
            }
            if !anchors
                .iter()
                .any(|anchor| distance_nm(layer, object, *anchor).is_some_and(|d| d <= radius))
            {
                continue;
            }
            let Some(bounds) = layer.object_bounds_geometry(object) else {
                continue;
            };
            result.total += 1;
            if result.objects.len() >= limit {
                continue;
            }
            result.objects.push(NearbyObject {
                hit,
                kind: object.kind,
                aperture: object.aperture,
                width_nm: object.width.get(),
                bounds_nm: [
                    bounds.min().x.get(),
                    bounds.min().y.get(),
                    bounds.max().x.get(),
                    bounds.max().y.get(),
                ],
                net: layer
                    .object_attributes(object)
                    .and_then(|attributes| attributes.get(".N").cloned()),
            });
        }
    }
    result
}

/// One line of the finding card's compared-object list.
///
/// The coordinates are absolute board millimetres, the same frame the report
/// prints; a card that showed coordinates relative to the datum would send the
/// reader to a different place than the finding's own position.
pub(crate) fn nearby_line(localizer: &etcharion_i18n::Localizer, object: &NearbyObject) -> String {
    let kind = crate::object_info::object_kind_name(localizer, object.kind);
    let [min_x, min_y, max_x, max_y] = object.bounds_nm;
    let width = (max_x - min_x) as f64 / 1e6;
    let height = (max_y - min_y) as f64 / 1e6;
    let size = match object.kind {
        ObjectKind::Flash => format!("D{}", object.aperture),
        ObjectKind::Trace | ObjectKind::Arc | ObjectKind::Polygon => {
            format!("{:.3} mm", Nm::new(object.width_nm).to_mm())
        }
        ObjectKind::Region => format!("{width:.3} × {height:.3} mm"),
    };
    let centre_x = (min_x + max_x) as f64 / 2e6;
    let centre_y = (min_y + max_y) as f64 / 2e6;
    let net = object
        .net
        .as_ref()
        .map(|net| format!(" · {net}"))
        .unwrap_or_default();
    format!("{kind} {size} · {centre_x:.4}, {centre_y:.4} mm{net}")
}

/// Where a finding points on the current board.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum LayerState {
    /// The finding is about components or the board, not a layer.
    NotLayer,
    /// The layer exists and is switched on.
    Shown(usize),
    /// The layer exists and is switched off.
    Hidden(usize),
    /// The report names a layer this board no longer has.
    Missing,
}

/// The board layer a finding points at, when the board still has it.
///
/// `Finding::layer_index` is authoritative: the UI never has to guess a layer
/// from a name. A stale report may carry only the name, so an exact match is
/// tried first and then a case-insensitive one, because a report written before
/// layer names were normalised can say `Top` for the board's `top`. A name that
/// matches no layer is not "hidden": it describes a board that is no longer
/// open.
pub(crate) fn layer_index(board: &Board, finding: &etcharion_dfm::Finding) -> Option<usize> {
    if let Some(index) = finding.layer_index {
        let layer = board.layers.get(index)?;
        return (finding.layer.is_empty() || layer.name == finding.layer).then_some(index);
    }
    if finding.layer.is_empty() {
        return None;
    }
    board
        .layers
        .iter()
        .position(|layer| layer.name == finding.layer)
        .or_else(|| {
            board
                .layers
                .iter()
                .position(|layer| layer.name.eq_ignore_ascii_case(&finding.layer))
        })
}

/// Whether the finding's layer exists and is switched on.
pub(crate) fn layer_state(
    board: &Board,
    visible: &[bool],
    finding: &etcharion_dfm::Finding,
) -> LayerState {
    if finding.layer.is_empty() && finding.layer_index.is_none() {
        return LayerState::NotLayer;
    }
    let Some(index) = layer_index(board, finding) else {
        return LayerState::Missing;
    };
    if visible.get(index).copied().unwrap_or(false) {
        LayerState::Shown(index)
    } else {
        LayerState::Hidden(index)
    }
}

/// What the finding card shows under the measurement table.
pub(crate) enum FindingCard {
    /// Components or the board: no layer is isolated, only the site is marked.
    NotLayer,
    /// The report names a layer this board does not have.
    Missing,
    /// The layer is switched off; the card names it and offers Show all layers.
    Hidden(usize),
    /// The layer is on; these are the objects the finding compared.
    Objects(NearbyObjects),
}

/// Picks the card body and the objects to mark for a finding.
pub(crate) fn finding_card(
    index: &PickIndex,
    board: &Board,
    finding: &etcharion_dfm::Finding,
    site: &etcharion_dfm::Site,
    visible: &[bool],
    limit: usize,
) -> FindingCard {
    match layer_state(board, visible, finding) {
        LayerState::NotLayer => FindingCard::NotLayer,
        LayerState::Missing => FindingCard::Missing,
        LayerState::Hidden(index) => FindingCard::Hidden(index),
        LayerState::Shown(_) => {
            FindingCard::Objects(nearby_objects(index, board, finding, site, visible, limit))
        }
    }
}

/// Shortest distance from a point to an object's copper, in nanometres.
fn distance_nm(
    layer: &etcharion_model::Layer,
    object: &etcharion_model::GraphicObject,
    point: [i64; 2],
) -> Option<i64> {
    let rings = layer.object_rings(object);
    if rings.is_empty() {
        return None;
    }
    let at = Point::new(Nm::new(point[0]), Nm::new(point[1]));
    let mut best = i64::MAX;
    for ring in &rings {
        if matches!(object.kind, ObjectKind::Flash | ObjectKind::Region) && point_in_ring(at, ring)
        {
            return Some(0);
        }
        if ring.len() == 1 {
            best = best.min(distance(at, ring[0]));
        }
        for pair in ring.windows(2) {
            best = best.min(point_segment(at, pair[0], pair[1]));
        }
    }
    if best == i64::MAX {
        return None;
    }
    // A stroke has a body: the centreline is half a width away from the edge.
    Some((best - object.width.get() / 2).max(0))
}

fn distance(left: Point, right: Point) -> i64 {
    let dx = left.x.get() as f64 - right.x.get() as f64;
    let dy = left.y.get() as f64 - right.y.get() as f64;
    dx.hypot(dy) as i64
}

fn point_segment(point: Point, start: Point, end: Point) -> i64 {
    let px = point.x.get() as f64;
    let py = point.y.get() as f64;
    let ax = start.x.get() as f64;
    let ay = start.y.get() as f64;
    let dx = (end.x.get() - start.x.get()) as f64;
    let dy = (end.y.get() - start.y.get()) as f64;
    let length_squared = dx * dx + dy * dy;
    let t = if length_squared <= f64::EPSILON {
        0.0
    } else {
        (((px - ax) * dx + (py - ay) * dy) / length_squared).clamp(0.0, 1.0)
    };
    let cx = ax + t * dx;
    let cy = ay + t * dy;
    (px - cx).hypot(py - cy) as i64
}

fn point_in_ring(point: Point, ring: &[Point]) -> bool {
    let x = point.x.get() as f64;
    let y = point.y.get() as f64;
    let mut inside = false;
    let mut previous = ring.last().copied();
    for current in ring {
        if let Some(previous) = previous {
            let (xi, yi) = (current.x.get() as f64, current.y.get() as f64);
            let (xj, yj) = (previous.x.get() as f64, previous.y.get() as f64);
            if (yi > y) != (yj > y) && x < (xj - xi) * (y - yi) / (yj - yi) + xi {
                inside = !inside;
            }
        }
        previous = Some(*current);
    }
    inside
}

/// A translucent version of the accent, used for the body of a mark.
fn tint(colour: egui::Color32) -> egui::Color32 {
    egui::Color32::from_rgba_unmultiplied(colour.r(), colour.g(), colour.b(), 64)
}

/// The shapes that mark a set of objects: a thick accent rim and a light tint.
///
/// Sizes are in points, so a trace is still visible at a fit zoom where its
/// micrometres are under a pixel. The caller adds these to the canvas painter.
pub(crate) fn highlight_shapes(
    board: &Board,
    hits: &[Hit],
    view: &View,
    colour: egui::Color32,
) -> Vec<egui::Shape> {
    let mut shapes = Vec::new();
    for hit in hits {
        let Some(layer) = board.layers.get(hit.layer) else {
            continue;
        };
        let Some(object) = layer.objects.get(hit.object) else {
            continue;
        };
        let rings = outline::rings(layer, object);
        match object.kind {
            ObjectKind::Trace | ObjectKind::Arc | ObjectKind::Polygon => {
                let close = outline::closed(object.kind);
                let ink = (object.width.get() as f32 / 1e6 * view.points_per_mm()).max(2.0);
                for ring in rings {
                    let points = ring
                        .iter()
                        .map(|point| view.screen(*point))
                        .collect::<Vec<_>>();
                    if points.len() == 1 {
                        shapes.push(egui::Shape::circle_filled(points[0], 3.0, tint(colour)));
                        shapes.push(egui::Shape::circle_stroke(
                            points[0],
                            4.0,
                            egui::Stroke::new(2.0, colour),
                        ));
                        continue;
                    }
                    let stroke = egui::Stroke::new((ink + 3.0).max(4.0), colour);
                    let body = egui::Stroke::new(ink, tint(colour));
                    if close && points.len() > 2 {
                        shapes.push(egui::Shape::closed_line(points.clone(), stroke));
                        shapes.push(egui::Shape::closed_line(points, body));
                    } else {
                        // A trace renders with round caps, so a butt-capped
                        // egui line left the rounded ends of an oblong pad
                        // unhighlighted.
                        let outer = (stroke.width * 0.5).max(2.0);
                        let caps = (points[0], *points.last().unwrap_or(&points[0]));
                        shapes.push(egui::Shape::line(points.clone(), stroke));
                        shapes.push(egui::Shape::circle_filled(caps.0, outer, colour));
                        shapes.push(egui::Shape::circle_filled(caps.1, outer, colour));
                        shapes.push(egui::Shape::line(points, body));
                        shapes.push(egui::Shape::circle_filled(caps.0, ink * 0.5, tint(colour)));
                        shapes.push(egui::Shape::circle_filled(caps.1, ink * 0.5, tint(colour)));
                    }
                }
            }
            ObjectKind::Region | ObjectKind::Flash => {
                for ring in rings {
                    let points = ring
                        .iter()
                        .map(|point| view.screen(*point))
                        .collect::<Vec<_>>();
                    if points.len() < 3 {
                        continue;
                    }
                    if convex(&points) {
                        shapes.push(egui::Shape::convex_polygon(
                            points,
                            tint(colour),
                            egui::Stroke::new(2.0, colour),
                        ));
                    } else {
                        // Avoid epaint closed-line miters that spike off concave pads.
                        let stroke = egui::Stroke::new(2.0, colour);
                        for (index, &start) in points.iter().enumerate() {
                            let end = points[(index + 1) % points.len()];
                            shapes.push(egui::Shape::line_segment([start, end], stroke));
                            shapes.push(egui::Shape::circle_filled(start, 1.0, colour));
                        }
                    }
                }
            }
        }
    }
    shapes
}

/// Whether a closed path can be filled by egui's convex tessellator.
fn convex(points: &[egui::Pos2]) -> bool {
    let mut sign = 0.0_f32;
    for index in 0..points.len() {
        let a = points[index];
        let b = points[(index + 1) % points.len()];
        let c = points[(index + 2) % points.len()];
        let cross = (b - a).x * (c - b).y - (b - a).y * (c - b).x;
        if cross.abs() < 1e-4 {
            continue;
        }
        if sign == 0.0 {
            sign = cross.signum();
        } else if cross.signum() != sign {
            return false;
        }
    }
    true
}

impl Shell {
    /// Marks the copper objects a finding compared.
    pub(crate) fn paint_finding_highlight(
        &self,
        painter: &egui::Painter,
        rect: egui::Rect,
        pixels_per_point: f32,
    ) {
        let Some(index) = self.ui.dfm.locate else {
            return;
        };
        let Some(finding) = self
            .dfm
            .as_ref()
            .and_then(|report| report.findings.get(index))
        else {
            return;
        };
        let site = focus_site(finding, self.ui.dfm.site);
        let visible = self.visible_flags();
        let view = View::new(*self.camera, rect, pixels_per_point);
        if layer_state(&self.board, &visible, finding) == LayerState::NotLayer {
            // Components and the board have no layer to isolate: mark the place
            // the finding points at, and let the card name what it compared.
            let point = view.screen([
                site.position_nm[0] as f32 / 1e6,
                site.position_nm[1] as f32 / 1e6,
            ]);
            let colour = self.theme.accent();
            painter.add(egui::Shape::circle_filled(point, 3.0, tint(colour)));
            painter.add(egui::Shape::circle_stroke(
                point,
                4.0,
                egui::Stroke::new(2.0, colour),
            ));
            return;
        }
        let near = nearby_objects(
            &self.index,
            &self.board,
            finding,
            &site,
            &visible,
            MAX_MARKS,
        );
        if near.objects.is_empty() {
            return;
        }
        let hits = near
            .objects
            .iter()
            .map(|object| object.hit)
            .collect::<Vec<_>>();
        for shape in highlight_shapes(&self.board, &hits, &view, self.theme.accent()) {
            painter.add(shape);
        }
    }

    /// Marks the selected copper, so a click is visible at any zoom.
    pub(crate) fn paint_selection_highlight(
        &self,
        painter: &egui::Painter,
        rect: egui::Rect,
        pixels_per_point: f32,
    ) {
        let hits = self.selected_hits();
        if hits.is_empty() {
            return;
        }
        let view = View::new(*self.camera, rect, pixels_per_point);
        for shape in highlight_shapes(&self.board, &hits, &view, self.theme.accent()) {
            painter.add(shape);
        }
    }
}

impl Shell {
    /// Adds the layer line and the compared objects under the finding table.
    ///
    /// The layer is resolved from the finding's board index, never from its name;
    /// a missing layer and a component or board finding each get their own line
    /// instead of the hidden-layer hint.
    pub(crate) fn finding_card_body(
        &self,
        ui: &mut egui::Ui,
        finding: &etcharion_dfm::Finding,
        site: &etcharion_dfm::Site,
    ) {
        let visible = self.visible_flags();
        match finding_card(
            &self.index,
            &self.board,
            finding,
            site,
            &visible,
            CARD_OBJECTS,
        ) {
            FindingCard::Hidden(index) => {
                let layer = self
                    .board
                    .layers
                    .get(index)
                    .map_or_else(|| finding.layer.clone(), |layer| layer.name.clone());
                ui.label(
                    egui::RichText::new(
                        self.localizer
                            .tr_args("dfm-layer-hidden", &[("layer", layer)]),
                    )
                    .size(10.5)
                    .color(self.theme.warn()),
                );
            }
            FindingCard::Missing => {
                ui.label(
                    egui::RichText::new(
                        self.localizer
                            .tr_args("dfm-layer-missing", &[("layer", finding.layer.clone())]),
                    )
                    .size(10.5)
                    .color(self.theme.warn()),
                );
            }
            FindingCard::NotLayer => {
                ui.label(
                    egui::RichText::new(self.localizer.tr("dfm-no-layer"))
                        .size(10.5)
                        .color(self.theme.text_tertiary()),
                );
            }
            FindingCard::Objects(near) if !near.objects.is_empty() => {
                ui.label(
                    egui::RichText::new(self.localizer.tr("dfm-nearby"))
                        .size(10.5)
                        .color(self.theme.text_tertiary()),
                );
                for object in &near.objects {
                    let line = nearby_line(&self.localizer, object);
                    ui.label(egui::RichText::new(line).size(10.5).monospace());
                }
                if near.total > near.objects.len() {
                    let count = (near.total - near.objects.len()).to_string();
                    ui.label(
                        egui::RichText::new(
                            self.localizer
                                .tr_args("dfm-nearby-more", &[("count", count)]),
                        )
                        .size(10.5)
                        .color(self.theme.text_tertiary()),
                    );
                }
            }
            FindingCard::Objects(_) => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use etcharion_model::{Layer, LayerSide};
    use etcharion_render::PickIndex;

    fn point(x_mm: f64, y_mm: f64) -> Point {
        Point::new(
            Nm::new((x_mm * 1_000_000.0) as i64),
            Nm::new((y_mm * 1_000_000.0) as i64),
        )
    }

    fn finding_with(layer: &str, layer_index: Option<usize>) -> etcharion_dfm::Finding {
        etcharion_dfm::Finding {
            rule: "copper.spacing".to_owned(),
            severity: etcharion_dfm::Severity::Error,
            layer: layer.to_owned(),
            layer_index,
            count: 1,
            measured_nm: 20_000,
            limit_nm: 20_000,
            position_nm: [0, 0],
            message: String::new(),
            sites: vec![etcharion_dfm::Site {
                position_nm: [0, 0],
                measured_nm: 20_000,
                a_nm: Some([0, 0]),
                b_nm: Some([0, 0]),
            }],
        }
    }

    fn finding(layer: &str) -> etcharion_dfm::Finding {
        finding_with(layer, None)
    }

    fn site() -> etcharion_dfm::Site {
        finding("F.Cu").sites[0].clone()
    }

    fn board_named(name: &str) -> Board {
        let mut layer = Layer::new(name, LayerKind::Copper, LayerSide::Top);
        layer.add_object(
            ObjectKind::Trace,
            0,
            Nm::new(100_000),
            &[point(0.0, 0.0), point(1.0, 0.0)],
            &[],
        );
        let mut board = Board::new();
        board.push(layer);
        board
    }

    fn board() -> Board {
        board_named("F.Cu")
    }

    #[test]
    fn the_query_finds_the_copper_at_a_site_and_not_across_a_five_millimetre_gap() {
        let mut layer = Layer::new("F.Cu", LayerKind::Copper, LayerSide::Top);
        layer.add_object(
            ObjectKind::Trace,
            0,
            Nm::new(100_000),
            &[point(0.0, 0.0), point(1.0, 0.0)],
            &[],
        );
        layer.add_object(
            ObjectKind::Trace,
            0,
            Nm::new(100_000),
            &[point(0.0, 5.0), point(1.0, 5.0)],
            &[],
        );
        let mut board = Board::new();
        board.push(layer);
        let index = PickIndex::build(&board);
        let found = nearby_objects(&index, &board, &finding("F.Cu"), &site(), &[true], 64);

        assert_eq!(found.total, 1, "only the trace at the site belongs to it");
        assert_eq!(found.objects[0].hit.object, 0);
        assert_eq!(
            found.objects[0].bounds_nm[3], 50_000,
            "half a 0.1 mm stroke above the centreline"
        );
    }

    #[test]
    fn the_card_list_stops_at_the_limit_and_still_counts_the_rest() {
        let mut layer = Layer::new("F.Cu", LayerKind::Copper, LayerSide::Top);
        for index in 0..8 {
            let y = index as f64 * 0.05;
            layer.add_object(
                ObjectKind::Trace,
                0,
                Nm::new(20_000),
                &[point(-0.5, y), point(0.5, y)],
                &[],
            );
        }
        let mut board = Board::new();
        board.push(layer);
        let index = PickIndex::build(&board);
        let mut finding = finding("F.Cu");
        finding.limit_nm = 1_000_000;
        let found = nearby_objects(&index, &board, &finding, &site(), &[true], CARD_OBJECTS);

        assert_eq!(found.objects.len(), CARD_OBJECTS);
        assert_eq!(found.total, 8, "the rest is counted for «and N more»");
    }

    #[test]
    fn the_painter_receives_a_shape_for_a_focused_finding() {
        let board = board();
        let index = PickIndex::build(&board);
        let found = nearby_objects(&index, &board, &finding("F.Cu"), &site(), &[true], 64);
        assert_eq!(found.total, 1);
        let view = View::new(
            etcharion_render::Camera {
                centre: [0.0, 0.0],
                scale: 40.0,
            },
            egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(800.0, 600.0)),
            1.0,
        );
        let shapes = highlight_shapes(
            &board,
            &found
                .objects
                .iter()
                .map(|object| object.hit)
                .collect::<Vec<_>>(),
            &view,
            egui::Color32::YELLOW,
        );
        assert!(!shapes.is_empty(), "a focused finding paints");
    }

    #[test]
    fn the_painter_receives_a_shape_for_a_selected_object() {
        let board = board();
        let view = View::new(
            etcharion_render::Camera {
                centre: [0.0, 0.0],
                scale: 4.0,
            },
            egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(800.0, 600.0)),
            1.0,
        );
        let shapes = highlight_shapes(
            &board,
            &[Hit {
                layer: 0,
                object: 0,
            }],
            &view,
            egui::Color32::YELLOW,
        );
        assert!(!shapes.is_empty(), "a clicked object paints at a fit zoom");
    }

    #[test]
    fn a_large_selection_is_highlighted_object_by_object_past_the_finding_cap() {
        let mut layer = Layer::new("F.Cu", LayerKind::Copper, LayerSide::Top);
        const COUNT: usize = MAX_MARKS + 6;
        for index in 0..COUNT {
            let y = index as f64 * 0.01;
            layer.add_object(
                ObjectKind::Trace,
                0,
                Nm::new(20_000),
                &[point(0.0, y), point(0.5, y)],
                &[],
            );
        }
        let mut board = Board::new();
        board.push(layer);
        let hits = (0..COUNT)
            .map(|object| Hit { layer: 0, object })
            .collect::<Vec<_>>();
        let view = View::new(
            etcharion_render::Camera {
                centre: [0.0, 0.0],
                scale: 40.0,
            },
            egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(800.0, 600.0)),
            1.0,
        );
        let shapes = highlight_shapes(&board, &hits, &view, egui::Color32::YELLOW);
        assert!(
            shapes.len() >= COUNT * 2,
            "every selected object keeps its outline and tint, not only {MAX_MARKS}"
        );
    }

    #[test]
    fn a_selected_trace_highlights_its_round_end_caps() {
        let mut layer = Layer::new("F.Cu", LayerKind::Copper, LayerSide::Top);
        layer.add_object(
            ObjectKind::Trace,
            0,
            Nm::new(500_000),
            &[point(0.0, 0.0), point(0.0, 1.0)],
            &[],
        );
        let mut board = Board::new();
        board.push(layer);
        let view = View::new(
            etcharion_render::Camera {
                centre: [0.0, 0.5],
                scale: 40.0,
            },
            egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(800.0, 600.0)),
            1.0,
        );
        let shapes = highlight_shapes(
            &board,
            &[Hit {
                layer: 0,
                object: 0,
            }],
            &view,
            egui::Color32::YELLOW,
        );
        let radius = 0.5 * 40.0 * 0.5;
        let start = view.screen([0.0, 0.0]);
        let end = view.screen([0.0, 1.0]);
        for cap in [start, end] {
            assert!(
                shapes.iter().any(|shape| matches!(
                    shape,
                    egui::Shape::Circle(circle)
                        if (circle.center - cap).length() < 0.01
                            && (circle.radius - radius).abs() < 0.01
                )),
                "the trace cap at {cap:?} was not highlighted"
            );
        }
    }

    #[test]
    fn a_hidden_layer_still_gives_the_camera_a_target_and_says_it_is_hidden() {
        let board = board();
        let finding = finding("F.Cu");
        let site = focus_site(&finding, 0);
        assert_eq!(site.position_nm, [0, 0], "the camera target does not move");
        assert_eq!(
            layer_state(&board, &[false], &finding),
            LayerState::Hidden(0)
        );
        assert_eq!(layer_state(&board, &[true], &finding), LayerState::Shown(0));
    }

    #[test]
    fn a_finding_on_the_visible_top_layer_shows_the_objects_it_compared() {
        let board = board_named("top");
        let index = PickIndex::build(&board);
        let finding = finding_with("top", Some(0));
        let card = finding_card(&index, &board, &finding, &site(), &[true], CARD_OBJECTS);
        match card {
            FindingCard::Objects(near) => {
                assert_eq!(near.total, 1, "the trace under the site is compared");
            }
            _ => panic!("a visible layer must show its objects"),
        }
    }

    #[test]
    fn a_hidden_top_layer_shows_the_hidden_hint_and_no_objects() {
        let board = board_named("top");
        let index = PickIndex::build(&board);
        let finding = finding_with("top", Some(0));
        assert!(matches!(
            finding_card(&index, &board, &finding, &site(), &[false], CARD_OBJECTS),
            FindingCard::Hidden(0)
        ));
        assert_eq!(
            nearby_objects(&index, &board, &finding, &site(), &[false], 64).total,
            0
        );
    }

    #[test]
    fn a_layer_that_differs_only_in_case_resolves_to_the_same_layer() {
        let board = board_named("top");
        let index = PickIndex::build(&board);
        // A report written before the index was carried says `TOP`; the board
        // says `top`, and that is still the same layer.
        let finding = finding("TOP");
        assert_eq!(layer_index(&board, &finding), Some(0));
        assert!(matches!(
            finding_card(&index, &board, &finding, &site(), &[true], CARD_OBJECTS),
            FindingCard::Objects(_)
        ));
    }

    #[test]
    fn an_assembly_finding_is_not_hidden_on_any_layer() {
        let board = board_named("top");
        let index = PickIndex::build(&board);
        let mut finding = finding_with("", None);
        finding.rule = "assembly.missing".to_owned();
        for visible in [[true], [false]] {
            assert_eq!(
                layer_state(&board, &visible, &finding),
                LayerState::NotLayer,
                "assembly findings are not tied to a layer"
            );
            assert!(matches!(
                finding_card(&index, &board, &finding, &site(), &visible, CARD_OBJECTS),
                FindingCard::NotLayer
            ));
        }
    }

    #[test]
    fn a_stale_report_layer_shows_no_objects_and_no_hidden_hint() {
        let board = board_named("top");
        let index = PickIndex::build(&board);
        for finding in [finding("Top parts"), finding_with("top", Some(7))] {
            assert!(
                matches!(
                    finding_card(&index, &board, &finding, &site(), &[true], CARD_OBJECTS),
                    FindingCard::Missing
                ),
                "a layer the board no longer has is missing, not hidden"
            );
            assert_eq!(
                nearby_objects(&index, &board, &finding, &site(), &[true], 64).total,
                0
            );
        }
    }
}
