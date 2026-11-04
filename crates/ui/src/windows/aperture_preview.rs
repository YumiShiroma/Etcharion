//! The aperture preview.
//!
//! The same outline the board pass draws, fitted to the panel, with the size
//! written on it: a pad is judged by how many millimetres it is, not by how it
//! fills an empty square. The shape as loaded stays visible as a violet dashed
//! ghost so an edit is compared with something.

use super::aperture_state::GHOST;
use crate::*;

impl Shell {
    /// The preview: outlines, dimensions and the loaded ghost.
    pub(crate) fn aperture_preview(&mut self, ui: &mut egui::Ui) {
        let available = ui.available_size();
        let (rect, _) = ui.allocate_exact_size(available, egui::Sense::hover());
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, egui::CornerRadius::same(6), self.theme.field());
        self.preview_grid(&painter, rect);
        let edited = self.aperture_shape();
        let Some(rings) = edited.outline() else {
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
        if let Some(original) = self.aperture_state.original.as_ref()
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
        let to_screen = |point: &Point| {
            egui::pos2(
                centre.x + point.x.get() as f32 * scale,
                centre.y - point.y.get() as f32 * scale,
            )
        };

        for ring in &originals {
            let points = ring.iter().map(to_screen).collect::<Vec<_>>();
            for segment in dashed(&points, 6.0, 4.0) {
                painter.line_segment(segment, egui::Stroke::new(1.4, GHOST));
            }
        }
        let fill = self.theme.accent_soft();
        let stroke = egui::Stroke::new(1.5, self.theme.accent());
        let mut drawn = Vec::new();
        for ring in &rings {
            let points = ring.iter().map(to_screen).collect::<Vec<_>>();
            drawn.extend(points.iter().copied());
            if points.len() >= 3 {
                painter.add(egui::Shape::convex_polygon(
                    points.clone(),
                    fill,
                    egui::Stroke::NONE,
                ));
                painter.add(egui::Shape::closed_line(points, stroke));
            }
        }
        // A vertex the edit moved is marked, so a hand-drawn outline can be
        // checked corner by corner.
        if self.aperture_shape == ShapeChoice::Outline && self.field_marks().any() {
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
        let (width_mm, height_mm) = if self.aperture_shape == ShapeChoice::Outline {
            (bounds.width() / scale / 1e6, bounds.height() / scale / 1e6)
        } else {
            (self.aperture_width_mm, self.aperture_height_mm)
        };
        self.dimension_width(&painter, rect, bounds, width_mm);
        if !matches!(
            self.aperture_shape,
            ShapeChoice::Circle | ShapeChoice::Polygon
        ) {
            self.dimension_height(&painter, rect, bounds, height_mm);
        }
        if self.field_marks().any() {
            painter.text(
                egui::pos2(rect.left() + 10.0, rect.top() + 12.0),
                egui::Align2::LEFT_CENTER,
                self.localizer.tr("aperture-original"),
                egui::FontId::proportional(10.0),
                self.theme.text_tertiary(),
            );
        }
    }

    /// The width above the shape, or the diameter when that is the parameter.
    fn dimension_width(
        &self,
        painter: &egui::Painter,
        rect: egui::Rect,
        bounds: egui::Rect,
        value: f32,
    ) {
        let y = (bounds.top() - 24.0).max(rect.top() + 26.0);
        let stroke = egui::Stroke::new(1.0, self.theme.text_tertiary());
        painter.line_segment(
            [egui::pos2(bounds.left(), y), egui::pos2(bounds.right(), y)],
            stroke,
        );
        for x in [bounds.left(), bounds.right()] {
            painter.line_segment([egui::pos2(x, y - 4.0), egui::pos2(x, y + 4.0)], stroke);
        }
        let text = if matches!(
            self.aperture_shape,
            ShapeChoice::Circle | ShapeChoice::Polygon
        ) {
            format!("Ø {value:.3} mm")
        } else {
            format!("{value:.3} mm")
        };
        dimension_label(
            painter,
            egui::pos2(bounds.center().x, y - 11.0),
            &text,
            self.theme.text_secondary(),
            self.theme.field(),
        );
    }

    /// The height on the right, for shapes that carry one.
    fn dimension_height(
        &self,
        painter: &egui::Painter,
        rect: egui::Rect,
        bounds: egui::Rect,
        value: f32,
    ) {
        let x = (bounds.right() + 26.0).min(rect.right() - 30.0);
        let stroke = egui::Stroke::new(1.0, self.theme.text_tertiary());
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
            self.theme.text_secondary(),
            self.theme.field(),
        );
    }

    /// The dashed grid behind the preview, with a stronger line every 50 px.
    fn preview_grid(&self, painter: &egui::Painter, rect: egui::Rect) {
        // A grid gives the eye a scale: an aperture is judged against the steps,
        // not against the empty panel.
        let mut x = rect.left() + 10.0;
        while x < rect.right() {
            let major = ((x - rect.left()) / 50.0).fract() < 0.01;
            painter.line_segment(
                [egui::pos2(x, rect.top()), egui::pos2(x, rect.bottom())],
                egui::Stroke::new(
                    0.6,
                    if major {
                        self.theme.panel_stroke()
                    } else {
                        self.theme.field()
                    },
                ),
            );
            x += 10.0;
        }
        let mut y = rect.top() + 10.0;
        while y < rect.bottom() {
            let major = ((y - rect.top()) / 50.0).fract() < 0.01;
            painter.line_segment(
                [egui::pos2(rect.left(), y), egui::pos2(rect.right(), y)],
                egui::Stroke::new(
                    0.6,
                    if major {
                        self.theme.panel_stroke()
                    } else {
                        self.theme.field()
                    },
                ),
            );
            y += 10.0;
        }
        painter.line_segment(
            [
                egui::pos2(rect.center().x, rect.top()),
                egui::pos2(rect.center().x, rect.bottom()),
            ],
            egui::Stroke::new(0.8, self.theme.panel_stroke()),
        );
        painter.line_segment(
            [
                egui::pos2(rect.left(), rect.center().y),
                egui::pos2(rect.right(), rect.center().y),
            ],
            egui::Stroke::new(0.8, self.theme.panel_stroke()),
        );
        painter.rect_stroke(
            rect,
            egui::CornerRadius::same(6),
            egui::Stroke::new(1.0, self.theme.panel_stroke()),
            egui::StrokeKind::Inside,
        );
    }
}

/// A label on a filled plate, so a dimension reads over the grid.
fn dimension_label(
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
        egui::FontId::monospace(10.0),
        colour,
    );
}

/// The corners of everything drawn, in nanometres.
#[derive(Default)]
struct Extent {
    min: (i64, i64),
    max: (i64, i64),
    seen: bool,
}

impl Extent {
    fn add(&mut self, ring: &[Point]) {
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
    fn width(&self) -> f32 {
        (self.max.0 - self.min.0) as f32
    }

    /// The height of the box, in nanometres.
    fn height(&self) -> f32 {
        (self.max.1 - self.min.1) as f32
    }

    /// The centre of the box, in nanometres.
    fn centre(&self) -> (f32, f32) {
        (
            (self.min.0 + self.max.0) as f32 * 0.5,
            (self.min.1 + self.max.1) as f32 * 0.5,
        )
    }
}

/// The screen box around a set of points.
fn bounds_of(points: &[egui::Pos2]) -> egui::Rect {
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

/// Splits a closed ring into dash segments in screen space.
///
/// egui has no dashed stroke, and a second colour alone was not enough to tell
/// "as loaded" from "as edited".
fn dashed(points: &[egui::Pos2], dash: f32, gap: f32) -> Vec<[egui::Pos2; 2]> {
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
