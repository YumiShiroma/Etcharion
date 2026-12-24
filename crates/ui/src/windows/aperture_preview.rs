//! The aperture preview.
//!
//! The same outline the board pass draws, fitted to the panel, with the size
//! written on it: a pad is judged by how many millimetres it is, not by how it
//! fills an empty square. The shape as loaded stays visible as a violet dashed
//! ghost so an edit is compared with something.

use crate::*;

impl Shell {
    /// The preview: outlines, dimensions and the loaded ghost.
    pub(crate) fn aperture_preview(&mut self, ui: &mut egui::Ui) {
        let available = ui.available_size();
        let (rect, _) = ui.allocate_exact_size(available, egui::Sense::hover());
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, egui::CornerRadius::same(6), self.theme.field());
        let edited = self.aperture_shape();
        let Some(rings) = edited.outline() else {
            preview_grid(&painter, self.theme, self.editors.ppp, rect, rect.center());
            painter.text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                self.localizer.tr("aperture-no-outline"),
                egui::FontId::proportional(11.0),
                self.theme.text_tertiary(),
            );
            return;
        };
        let mut extent = Extent::default();
        for ring in &rings {
            extent.add(ring);
        }
        // The shape as loaded stays visible when it differs: an edit is only
        // meaningful next to what it replaced.
        let mut originals = Vec::new();
        if let Some(original) = self.editors.aperture_state.original.as_ref()
            && *original != edited
            && let Some(original_rings) = original.outline()
        {
            for ring in &original_rings {
                extent.add(ring);
            }
            originals = original_rings;
        }
        // Room for the dimensions: the height sits on the right, so that side
        // keeps more empty space than the left.
        let scale = ((rect.width() - 64.0 - 92.0).max(40.0) / extent.width().max(1_000_000.0))
            .min((rect.height() - 56.0 - 44.0).max(40.0) / extent.height().max(1_000_000.0));
        let centre = egui::pos2(
            rect.center().x - 14.0 - extent.centre().0 * scale,
            rect.center().y + extent.centre().1 * scale,
        );
        // The grid is anchored to the shape, not to the panel: the pad sits on a
        // crossing, which is what makes "centred" visible at a glance.
        preview_grid(&painter, self.theme, self.editors.ppp, rect, centre);
        let to_screen = |point: &Point| {
            egui::pos2(
                centre.x + point.x.get() as f32 * scale,
                centre.y - point.y.get() as f32 * scale,
            )
        };

        for ring in &originals {
            let points = ring.iter().map(to_screen).collect::<Vec<_>>();
            for segment in dashed(&points, 6.0, 4.0) {
                painter.line_segment(segment, egui::Stroke::new(1.4, self.theme.ghost()));
            }
        }
        let fill = self.theme.accent_soft();
        let stroke = egui::Stroke::new(1.5, self.theme.accent());
        let mut drawn = Vec::new();
        for ring in &rings {
            let points = ring.iter().map(to_screen).collect::<Vec<_>>();
            drawn.extend(points.iter().copied());
            for shape in filled_ring(&points, fill, stroke) {
                painter.add(shape);
            }
        }
        // A vertex the edit moved is marked, so a hand-drawn outline can be
        // checked corner by corner.
        if self.editors.aperture_shape == ShapeChoice::Outline && self.field_marks().any() {
            for ring in &rings {
                for point in ring {
                    painter.circle_filled(to_screen(point), 2.5, self.theme.accent());
                }
            }
        }
        if drawn.is_empty() {
            return;
        }
        let bounds = bounds_of(&drawn);
        let (width_mm, height_mm) = if self.editors.aperture_shape == ShapeChoice::Outline {
            (bounds.width() / scale / 1e6, bounds.height() / scale / 1e6)
        } else {
            (
                self.editors.aperture_width_mm,
                self.editors.aperture_height_mm,
            )
        };
        self.aperture_dimensions(&painter, rect, bounds, width_mm, height_mm);
        if self.field_marks().any() {
            painter.text(
                egui::pos2(rect.left() + 10.0, rect.top() + 12.0),
                egui::Align2::LEFT_CENTER,
                self.localizer.tr("aperture-original"),
                egui::FontId::proportional(10.5),
                self.theme.text_tertiary(),
            );
        }
    }
}

impl Shell {
    /// The width above the shape and the height on the right.
    fn aperture_dimensions(
        &self,
        painter: &egui::Painter,
        rect: egui::Rect,
        bounds: egui::Rect,
        width_mm: f32,
        height_mm: f32,
    ) {
        let circle = matches!(
            self.editors.aperture_shape,
            ShapeChoice::Circle | ShapeChoice::Polygon
        );
        dimension_width(
            painter,
            self.theme,
            rect,
            bounds,
            width_mm,
            circle,
            self.theme.field(),
        );
        if !circle {
            dimension_height(
                painter,
                self.theme,
                rect,
                bounds,
                height_mm,
                self.theme.field(),
            );
        }
    }
}

/// The width above the shape, or the diameter when that is the parameter.
pub(super) fn dimension_width(
    painter: &egui::Painter,
    theme: Theme,
    rect: egui::Rect,
    bounds: egui::Rect,
    value: f32,
    circle: bool,
    background: egui::Color32,
) {
    let y = (bounds.top() - 24.0).max(rect.top() + 26.0);
    let stroke = egui::Stroke::new(1.0, theme.text_tertiary());
    painter.line_segment(
        [egui::pos2(bounds.left(), y), egui::pos2(bounds.right(), y)],
        stroke,
    );
    for x in [bounds.left(), bounds.right()] {
        painter.line_segment([egui::pos2(x, y - 4.0), egui::pos2(x, y + 4.0)], stroke);
    }
    let text = if circle {
        format!("Ø {value:.3} mm")
    } else {
        format!("{value:.3} mm")
    };
    dimension_label(
        painter,
        egui::pos2(bounds.center().x, y - 11.0),
        &text,
        theme.text_secondary(),
        background,
    );
}

/// The height on the right, for shapes that carry one.
pub(super) fn dimension_height(
    painter: &egui::Painter,
    theme: Theme,
    rect: egui::Rect,
    bounds: egui::Rect,
    value: f32,
    background: egui::Color32,
) {
    let x = (bounds.right() + 26.0).min(rect.right() - 30.0);
    let stroke = egui::Stroke::new(1.0, theme.text_tertiary());
    painter.line_segment(
        [egui::pos2(x, bounds.top()), egui::pos2(x, bounds.bottom())],
        stroke,
    );
    for y in [bounds.top(), bounds.bottom()] {
        painter.line_segment([egui::pos2(x - 4.0, y), egui::pos2(x + 4.0, y)], stroke);
    }
    dimension_label(
        painter,
        egui::pos2(x + 12.0, bounds.center().y),
        &format!("{value:.3} mm"),
        theme.text_secondary(),
        background,
    );
}

/// The grid behind the preview, anchored on the shape's centre.
///
/// Indexed from the centre outwards: every line is an integer multiple of
/// the step, so nothing coincides or lands a float error away from its
/// major, and the centre is a crossing by construction.
pub(super) fn preview_grid(
    painter: &egui::Painter,
    theme: Theme,
    ppp: f32,
    rect: egui::Rect,
    centre: egui::Pos2,
) {
    const MAJOR: i32 = 5;
    // Whole device pixels: a 0.6 px line at a fractional coordinate covers
    // two columns at half strength, which reads as a doubled, broken grid.
    let ppp = ppp.max(1.0);
    let pixel = 1.0 / ppp;
    let step = (10.0 * ppp).round() / ppp;
    let snap = |value: f32| ((value * ppp).floor() + 0.5) * pixel;
    let minor = egui::Stroke::new(pixel, theme.panel_stroke().linear_multiply(0.5));
    let major = egui::Stroke::new(pixel, theme.panel_stroke());
    let axis = egui::Stroke::new(pixel, theme.text_tertiary().linear_multiply(0.6));
    let columns = (rect.width() * 0.5 / step).ceil() as i32 + 1;
    for index in -columns..=columns {
        let x = snap(centre.x + index as f32 * step);
        if x < rect.left() || x > rect.right() {
            continue;
        }
        let stroke = if index == 0 {
            axis
        } else if index % MAJOR == 0 {
            major
        } else {
            minor
        };
        painter.line_segment(
            [egui::pos2(x, rect.top()), egui::pos2(x, rect.bottom())],
            stroke,
        );
    }
    let rows = (rect.height() * 0.5 / step).ceil() as i32 + 1;
    for index in -rows..=rows {
        let y = snap(centre.y + index as f32 * step);
        if y < rect.top() || y > rect.bottom() {
            continue;
        }
        let stroke = if index == 0 {
            axis
        } else if index % MAJOR == 0 {
            major
        } else {
            minor
        };
        painter.line_segment(
            [egui::pos2(rect.left(), y), egui::pos2(rect.right(), y)],
            stroke,
        );
    }
    painter.rect_stroke(
        rect,
        egui::CornerRadius::same(6),
        egui::Stroke::new(1.0, theme.panel_stroke()),
        egui::StrokeKind::Inside,
    );
}

/// A label on a filled plate, so a dimension reads over the grid.
pub(super) fn dimension_label(
    painter: &egui::Painter,
    centre: egui::Pos2,
    text: &str,
    colour: egui::Color32,
    background: egui::Color32,
) {
    let width = text.len() as f32 * 6.2 + 10.0;
    painter.rect_filled(
        egui::Rect::from_center_size(centre, egui::vec2(width, 17.0)),
        egui::CornerRadius::same(3),
        background,
    );
    painter.text(
        centre,
        egui::Align2::CENTER_CENTER,
        text,
        egui::FontId::monospace(10.5),
        colour,
    );
}

/// The corners of everything drawn, in nanometres.
#[derive(Default)]
pub(super) struct Extent {
    min: (i64, i64),
    max: (i64, i64),
    seen: bool,
}

impl Extent {
    pub(super) fn add(&mut self, ring: &[Point]) {
        for point in ring {
            let (x, y) = (point.x.get(), point.y.get());
            if !self.seen {
                self.min = (x, y);
                self.max = (x, y);
                self.seen = true;
            } else {
                self.min.0 = self.min.0.min(x);
                self.min.1 = self.min.1.min(y);
                self.max.0 = self.max.0.max(x);
                self.max.1 = self.max.1.max(y);
            }
        }
    }

    /// The width of the box, in nanometres.
    pub(super) fn width(&self) -> f32 {
        (self.max.0 - self.min.0) as f32
    }

    /// The height of the box, in nanometres.
    pub(super) fn height(&self) -> f32 {
        (self.max.1 - self.min.1) as f32
    }

    /// The centre of the box, in nanometres.
    pub(super) fn centre(&self) -> (f32, f32) {
        (
            (self.min.0 + self.max.0) as f32 * 0.5,
            (self.min.1 + self.max.1) as f32 * 0.5,
        )
    }
}

/// The screen box around a set of points.
pub(super) fn bounds_of(points: &[egui::Pos2]) -> egui::Rect {
    let mut min = points[0];
    let mut max = points[0];
    for point in points {
        min.x = min.x.min(point.x);
        min.y = min.y.min(point.y);
        max.x = max.x.max(point.x);
        max.y = max.y.max(point.y);
    }
    egui::Rect::from_min_max(min, max)
}

/// The fill and then the outline of one ring.
///
/// The fill is a single mesh, not a `convex_polygon` per ear. epaint builds a
/// miter normal at every path vertex before feathering, and the length there is
/// `1 / sin²(θ/2)` for a corner of angle θ. An ear clipped from a rounded notch
/// can be a sliver with an almost straight angle, so its normal is enormous and
/// the fill is sheared into spikes far beyond the plate. A mesh is used as it
/// is, so only the ring's own points reach the screen; the outline still carries
/// the stroke's antialiasing.
pub(super) fn filled_ring(
    points: &[egui::Pos2],
    fill: egui::Color32,
    stroke: egui::Stroke,
) -> Vec<egui::Shape> {
    let mut shapes = Vec::new();
    if points.len() < 3 {
        return shapes;
    }
    let mut mesh = egui::Mesh::default();
    for triangle in triangulate(points) {
        let base = mesh.vertices.len() as u32;
        for point in triangle {
            mesh.colored_vertex(point, fill);
        }
        mesh.add_triangle(base, base + 1, base + 2);
    }
    shapes.push(egui::Shape::mesh(mesh));
    shapes.push(egui::Shape::closed_line(points.to_vec(), stroke));
    shapes
}

/// Splits a ring into triangles by ear clipping.
///
/// `egui::Shape::convex_polygon` closes across a notch, so a concave home plate
/// filled with it covers the cut. The ring itself is left untouched: the
/// outline is still the model's points in the model's order, and only the
/// interior is triangulated.
pub(super) fn triangulate(points: &[egui::Pos2]) -> Vec<[egui::Pos2; 3]> {
    let mut triangles = Vec::new();
    if points.len() < 3 {
        return triangles;
    }
    // A rounded ring whose corner centres coincide (every obround, and a
    // rounded rectangle whose radius is half its short side) repeats the point
    // where two arcs meet. A repeat is never a corner and, because the
    // inside test below includes the edges, it blocks every ear around it.
    let mut ring = Vec::with_capacity(points.len());
    for &point in points {
        if ring.last() != Some(&point) {
            ring.push(point);
        }
    }
    if ring.len() > 1 && ring.first() == ring.last() {
        ring.pop();
    }
    if ring.len() < 3 {
        return triangles;
    }
    // Every ear test below assumes the same winding, so a clockwise ring is
    // reversed before the first clip.
    if signed_area(&ring) < 0.0 {
        ring.reverse();
    }
    let mut guard = ring.len() * ring.len();
    while ring.len() > 3 && guard > 0 {
        guard -= 1;
        let mut clipped = false;
        for index in 0..ring.len() {
            let previous = (index + ring.len() - 1) % ring.len();
            let next = (index + 1) % ring.len();
            let ear = [ring[previous], ring[index], ring[next]];
            // A reflex or collinear corner is not an ear.
            if cross(ear[0], ear[1], ear[2]) <= f32::EPSILON {
                continue;
            }
            let blocked = ring.iter().enumerate().any(|(other, point)| {
                other != previous && other != index && other != next && in_triangle(*point, ear)
            });
            if blocked {
                continue;
            }
            triangles.push(ear);
            ring.remove(index);
            clipped = true;
            break;
        }
        if !clipped {
            break;
        }
    }
    if ring.len() == 3 {
        triangles.push([ring[0], ring[1], ring[2]]);
    }
    triangles
}

/// Twice the signed area of a closed ring; positive when it winds one way.
fn signed_area(points: &[egui::Pos2]) -> f32 {
    let mut sum = 0.0;
    for index in 0..points.len() {
        let a = points[index];
        let b = points[(index + 1) % points.len()];
        sum += a.x * b.y - b.x * a.y;
    }
    sum * 0.5
}

/// The turn at `b`: positive, zero or negative for left, straight and right.
fn cross(a: egui::Pos2, b: egui::Pos2, c: egui::Pos2) -> f32 {
    (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x)
}

/// Whether a point is inside a counter-clockwise triangle, edges included.
fn in_triangle(point: egui::Pos2, triangle: [egui::Pos2; 3]) -> bool {
    let a = cross(triangle[0], triangle[1], point);
    let b = cross(triangle[1], triangle[2], point);
    let c = cross(triangle[2], triangle[0], point);
    (a >= 0.0 && b >= 0.0 && c >= 0.0) || (a <= 0.0 && b <= 0.0 && c <= 0.0)
}

/// Splits a closed ring into dash segments in screen space.
///
/// egui has no dashed stroke, and a second colour alone was not enough to tell
/// "as loaded" from "as edited".
pub(super) fn dashed(points: &[egui::Pos2], dash: f32, gap: f32) -> Vec<[egui::Pos2; 2]> {
    let mut segments = Vec::new();
    if points.len() < 2 {
        return segments;
    }
    let step = dash + gap;
    // The ring is closed: the last pair runs from the final point back to the
    // first, which `windows` alone never yields.
    let mut pairs = points
        .windows(2)
        .map(|pair| (pair[0], pair[1]))
        .collect::<Vec<_>>();
    if let (Some(first), Some(last)) = (points.first(), points.last()) {
        pairs.push((*last, *first));
    }
    for (a, b) in pairs {
        let length = (b - a).length();
        if length <= f32::EPSILON {
            continue;
        }
        let direction = (b - a) / length;
        let mut travelled = 0.0;
        while travelled < length {
            let start = a + direction * travelled;
            let finish = a + direction * (travelled + dash).min(length);
            segments.push([start, finish]);
            travelled += step;
        }
    }
    segments
}

/// Paints a set of rings into a rectangle, fitted and centred.
///
/// The rows of the library and of the Gerber import show the geometry the model
/// holds, not a drawing of it: a macro with three parts looks like three parts.
pub(crate) fn paint_shape(
    painter: &egui::Painter,
    rect: egui::Rect,
    rings: &[Vec<Point>],
    colour: egui::Color32,
) {
    let mut extent = 1i64;
    for ring in rings {
        for point in ring {
            extent = extent.max(point.x.get().abs()).max(point.y.get().abs());
        }
    }
    let scale = rect.width().min(rect.height()) * 0.5 / extent as f32;
    for ring in rings {
        if ring.len() < 2 {
            continue;
        }
        let mut points = ring
            .iter()
            .map(|point| {
                egui::pos2(
                    rect.center().x + point.x.get() as f32 * scale,
                    rect.center().y - point.y.get() as f32 * scale,
                )
            })
            .collect::<Vec<_>>();
        if let Some(first) = points.first().copied() {
            points.push(first);
        }
        painter.add(egui::Shape::line(points, egui::Stroke::new(1.2, colour)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A home plate whose right edge carries a notch: concave by construction.
    fn notched_plate() -> Vec<egui::Pos2> {
        vec![
            egui::pos2(0.0, 0.0),
            egui::pos2(100.0, 0.0),
            egui::pos2(100.0, 40.0),
            egui::pos2(60.0, 40.0),
            egui::pos2(60.0, 60.0),
            egui::pos2(100.0, 60.0),
            egui::pos2(100.0, 100.0),
            egui::pos2(0.0, 100.0),
        ]
    }

    fn triangle_area(triangle: [egui::Pos2; 3]) -> f32 {
        cross(triangle[0], triangle[1], triangle[2]).abs() * 0.5
    }

    /// The even-odd test, independent of the triangulator's own predicates.
    fn inside(ring: &[egui::Pos2], point: egui::Pos2) -> bool {
        let mut inside = false;
        let mut previous = ring.len() - 1;
        for current in 0..ring.len() {
            let a = ring[current];
            let b = ring[previous];
            if (a.y > point.y) != (b.y > point.y)
                && point.x < (b.x - a.x) * (point.y - a.y) / (b.y - a.y) + a.x
            {
                inside = !inside;
            }
            previous = current;
        }
        inside
    }

    #[test]
    fn a_concave_ring_fills_its_whole_area_and_nothing_more() {
        let ring = notched_plate();
        let triangles = triangulate(&ring);
        assert_eq!(triangles.len(), ring.len() - 2, "one triangle per ear");
        let filled: f32 = triangles
            .iter()
            .map(|triangle| triangle_area(*triangle))
            .sum();
        let expected = signed_area(&ring).abs();
        assert!(
            (filled - expected).abs() < 0.01,
            "filled {filled}, ring {expected}"
        );
        for triangle in &triangles {
            let centre = egui::pos2(
                (triangle[0].x + triangle[1].x + triangle[2].x) / 3.0,
                (triangle[0].y + triangle[1].y + triangle[2].y) / 3.0,
            );
            assert!(
                inside(&ring, centre),
                "a triangle escaped through the notch at {centre:?}"
            );
        }
    }

    #[test]
    fn a_clockwise_ring_triangulates_the_same_way() {
        let mut ring = notched_plate();
        ring.reverse();
        let triangles = triangulate(&ring);
        let filled: f32 = triangles
            .iter()
            .map(|triangle| triangle_area(*triangle))
            .sum();
        assert!((filled - signed_area(&ring).abs()).abs() < 0.01);
    }

    /// The screenshot's plate, in screen space: 0.75 × 0.65 mm, cut 0.26,
    /// corner 0.176, turned a quarter clockwise, at the editor's scale.
    fn rotated_plate() -> (Vec<egui::Pos2>, f32) {
        use etcharion_model::{ApertureShape, Deg, HomePlateVariant, Nm};
        let shape = ApertureShape::HomePlate {
            width: Nm::new(750_000),
            height: Nm::new(650_000),
            cut: Nm::new(260_000),
            corner_radius: Nm::new(176_000),
            rotation: Deg::new(-90.0),
            variant: HomePlateVariant::RadiusInverted,
        };
        let ring = shape
            .outline()
            .expect("a home plate has an outline")
            .into_iter()
            .next()
            .expect("the outline is one ring");
        let scale = 4.0e-4;
        let points = ring
            .iter()
            .map(|point| {
                egui::pos2(
                    point.x.get() as f32 * scale,
                    -(point.y.get() as f32) * scale,
                )
            })
            .collect();
        let diagonal = ((750_000f64.powi(2) + 650_000f64.powi(2)).sqrt() * f64::from(scale)) as f32;
        (points, diagonal)
    }

    fn fill_shapes(points: &[egui::Pos2], theme: Theme) -> Vec<egui::Shape> {
        filled_ring(
            points,
            theme.accent_soft(),
            egui::Stroke::new(1.5, theme.accent()),
        )
    }

    #[test]
    fn a_rotated_home_plate_outline_has_no_edge_longer_than_its_diagonal() {
        let (points, diagonal) = rotated_plate();
        let shapes = fill_shapes(&points, Theme::Dark);
        let outline = shapes
            .iter()
            .find_map(|shape| match shape {
                egui::Shape::Path(path) => Some(&path.points),
                _ => None,
            })
            .expect("the ring keeps an outline");
        assert_eq!(outline.len(), points.len(), "the outline is the ring");
        for index in 0..outline.len() {
            let a = outline[index];
            let b = outline[(index + 1) % outline.len()];
            assert_ne!(a, b, "edge {index} repeats a point");
            let length = (b - a).length();
            assert!(
                length <= diagonal,
                "edge {index} is {length} px, longer than the {diagonal} px diagonal"
            );
        }
    }

    /// The fill used to be one `convex_polygon` per ear. epaint feathers every
    /// path vertex along a miter normal, and a sliver ear's near-zero angle made
    /// that normal thousands of pixels long, painting the spikes in the report.
    #[test]
    fn a_sliver_ear_does_not_shear_the_fill_outside_the_ring() {
        use egui::epaint::{ClippedShape, Primitive};
        let (points, _) = rotated_plate();
        // Room for the outline's half stroke and its one-pixel feather.
        let bounds = bounds_of(&points).expand(4.0);
        let clipped = fill_shapes(&points, Theme::Dark)
            .into_iter()
            .map(|shape| ClippedShape {
                clip_rect: egui::Rect::EVERYTHING,
                shape,
            })
            .collect();
        // The tessellator wants a font atlas, so give it one frame first.
        let context = egui::Context::default();
        let mut output = context.run_ui(egui::RawInput::default(), |_| {});
        output.textures_delta.clear();
        let mut vertices = 0;
        for primitive in context.tessellate(clipped, 1.0) {
            let Primitive::Mesh(mesh) = primitive.primitive else {
                continue;
            };
            for vertex in &mesh.vertices {
                assert!(
                    bounds.contains(vertex.pos),
                    "the fill reached {:?}, far outside {bounds:?}",
                    vertex.pos
                );
                vertices += 1;
            }
        }
        assert!(vertices > 0, "the ring filled nothing");
    }

    #[test]
    fn an_obround_preview_fills_its_whole_area_at_every_aspect_ratio() {
        use etcharion_model::{ApertureShape, Deg, Nm};
        let cases = [
            (700_000, 300_000),
            (300_000, 700_000),
            (500_000, 500_000),
            (500_000, 450_000),
            (1_000_000, 200_000),
        ];
        for (width, height) in cases {
            for angle in [0.0, 45.0, -90.0] {
                let shape = ApertureShape::Obround {
                    width: Nm::new(width),
                    height: Nm::new(height),
                    rotation: Deg::new(angle),
                };
                let ring = shape
                    .outline()
                    .expect("an obround has an outline")
                    .into_iter()
                    .next()
                    .expect("the outline is one ring");
                let scale = 4.0e-4;
                let points = ring
                    .iter()
                    .map(|point| {
                        egui::pos2(
                            point.x.get() as f32 * scale,
                            -(point.y.get() as f32) * scale,
                        )
                    })
                    .collect::<Vec<_>>();
                let triangles = triangulate(&points);
                let filled: f32 = triangles
                    .iter()
                    .map(|triangle| triangle_area(*triangle))
                    .sum();
                let expected = signed_area(&points).abs();
                assert!(
                    (filled - expected).abs() < 0.01,
                    "{width} x {height} at {angle}° filled {filled}, ring {expected}"
                );
            }
        }
    }
}
