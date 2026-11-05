//! Shapes, presets and the preview for the stencil paste editor.

use super::aperture_preview::{
    Extent, bounds_of, dashed, dimension_height, dimension_width, preview_grid,
};
use super::aperture_state::GHOST;
use super::stencil_aperture::PasteShape;
use super::stencil_widgets::preview_fill;
use crate::*;
use etcharion_model::Point;
use etcharion_model::{ApertureShape, CornerStyle, Deg, HomePlateVariant, Mirror, Nm};

/// Width, height, radius and angle of a shape for seeding.
pub(super) fn dimensions_of(shape: &ApertureShape) -> (i64, i64, i64, f64) {
    match shape {
        ApertureShape::Circle { diameter } => (diameter.get(), diameter.get(), 0, 0.0),
        ApertureShape::Rectangle {
            width,
            height,
            rotation,
            ..
        } => (width.get(), height.get(), 0, rotation.get()),
        ApertureShape::Obround {
            width,
            height,
            rotation,
        } => (width.get(), height.get(), 0, rotation.get()),
        ApertureShape::RoundedRectangle {
            width,
            height,
            radius,
            rotation,
        } => (width.get(), height.get(), radius.get(), rotation.get()),
        ApertureShape::HomePlate {
            width,
            height,
            rotation,
            ..
        } => (width.get(), height.get(), 0, rotation.get()),
        ApertureShape::Thermal { outer, .. } => (outer.get(), outer.get(), 0, 0.0),
        ApertureShape::DPack { width, height, .. } => (width.get(), height.get(), 0, 0.0),
        _ => (0, 0, 0, 0.0),
    }
}

/// The editor shape that best matches an aperture.
pub(super) fn paste_shape_of(shape: &ApertureShape) -> PasteShape {
    match shape {
        ApertureShape::Circle { .. } => PasteShape::Circle,
        ApertureShape::Obround { .. } => PasteShape::Obround,
        ApertureShape::RoundedRectangle { .. } => PasteShape::Rounded,
        _ => PasteShape::Rectangle,
    }
}

/// The library items and built-in presets the Library mode offers.
pub(super) fn stencil_choices(shell: &Shell) -> Vec<(String, ApertureShape)> {
    let mut choices = Vec::new();
    for item in shell
        .board
        .library
        .by_kind(etcharion_model::LibraryKind::Aperture)
    {
        if let Some(shape) = etcharion_ops::aperture_shape_of(item) {
            choices.push((item.name.clone(), shape));
        }
    }
    let nm = |value: f64| Nm::new((value * 1e6).round() as i64);
    for (name, shape) in [
        ("Circle 0.50", ApertureShape::Circle { diameter: nm(0.5) }),
        (
            "Rectangle 0.60",
            ApertureShape::Rectangle {
                width: nm(0.6),
                height: nm(0.6),
                rotation: Deg::ZERO,
                corner: CornerStyle::Square,
                mirror: Mirror::None,
                corner_size: Nm::ZERO,
            },
        ),
        (
            "Rounded 0.60 r0.10",
            ApertureShape::RoundedRectangle {
                width: nm(0.6),
                height: nm(0.6),
                radius: nm(0.1),
                rotation: Deg::ZERO,
            },
        ),
        (
            "Obround 0.75",
            ApertureShape::Obround {
                width: nm(0.75),
                height: nm(0.23),
                rotation: Deg::ZERO,
            },
        ),
        (
            "Inverted home plate 0.60",
            ApertureShape::HomePlate {
                width: nm(0.6),
                height: nm(0.6),
                cut: nm(0.2),
                rotation: Deg::ZERO,
                variant: HomePlateVariant::Inverted,
            },
        ),
        (
            "Thermal 1.20 / 0.60",
            ApertureShape::Thermal {
                outer: nm(1.2),
                inner: nm(0.6),
                spokes: 4,
                spoke_angle: Deg::new(45.0),
                gap: nm(0.2),
                rotation: Deg::ZERO,
            },
        ),
        (
            "D-pack 3 x 2",
            ApertureShape::DPack {
                width: nm(0.3),
                height: nm(0.3),
                gap_x: nm(0.2),
                gap_y: nm(0.2),
                columns: 3,
                rows: 2,
                rotation: Deg::ZERO,
            },
        ),
    ] {
        choices.push((name.to_owned(), shape));
    }
    choices
}

/// The shape part of an aperture summary, such as `circle 1.80`.
pub(super) fn shape_summary(shape: &ApertureShape) -> String {
    let (width, height, _, _) = dimensions_of(shape);
    let kind = match shape {
        ApertureShape::Circle { .. } => "circle",
        ApertureShape::Rectangle { .. } => "rectangle",
        ApertureShape::RoundedRectangle { .. } => "rounded",
        ApertureShape::Obround { .. } => "obround",
        ApertureShape::HomePlate { .. } => "home plate",
        ApertureShape::Thermal { .. } => "thermal",
        ApertureShape::DPack { .. } => "D-pack",
        _ => "aperture",
    };
    if matches!(shape, ApertureShape::Circle { .. }) {
        format!("{kind} {:.2}", width as f32 / 1e6)
    } else {
        format!(
            "{kind} {:.2} × {:.2}",
            width as f32 / 1e6,
            height as f32 / 1e6
        )
    }
}

/// The visual shrink for an opening that nearly matches the pad.
///
/// The mockup and the aperture editor both show a rim around the amber shape
/// even when the sizes are within two percent, so the drawing exaggerates that
/// gap; the numbers under the preview stay truthful.
pub(super) fn opening_inset(source_span: i64, open_span: i64) -> f32 {
    if source_span > 0 && open_span as f32 >= source_span as f32 * 0.97 {
        0.9
    } else {
        1.0
    }
}

/// Moves every ring by a nanometre offset.
pub(super) fn translate_rings(rings: &[Vec<Point>], dx: i64, dy: i64) -> Vec<Vec<Point>> {
    rings
        .iter()
        .map(|ring| {
            ring.iter()
                .map(|point| Point::new(Nm::new(point.x.get() + dx), Nm::new(point.y.get() + dy)))
                .collect()
        })
        .collect()
}

/// The bounding box of a set of rings: `(min_x, min_y, max_x, max_y)`.
fn ring_bounds(rings: &[Vec<Point>]) -> Option<(i64, i64, i64, i64)> {
    let mut min = [i64::MAX; 2];
    let mut max = [i64::MIN; 2];
    let mut seen = false;
    for ring in rings {
        for point in ring {
            min[0] = min[0].min(point.x.get());
            min[1] = min[1].min(point.y.get());
            max[0] = max[0].max(point.x.get());
            max[1] = max[1].max(point.y.get());
            seen = true;
        }
    }
    seen.then_some((min[0], min[1], max[0], max[1]))
}

/// Shrinks an opening that nearly matches its pad, per pad.
pub(super) fn inset_opening(opening: &[Vec<Point>], source: &[Vec<Point>]) -> Vec<Vec<Point>> {
    let (Some((omin_x, omin_y, omax_x, omax_y)), Some((smin_x, smin_y, smax_x, smax_y))) =
        (ring_bounds(opening), ring_bounds(source))
    else {
        return opening.to_vec();
    };
    let open_span = (omax_x - omin_x).max(omax_y - omin_y).max(1);
    let source_span = (smax_x - smin_x).max(smax_y - smin_y);
    if (opening_inset(source_span, open_span) - 1.0).abs() < f32::EPSILON {
        return opening.to_vec();
    }
    let cx = (omin_x + omax_x) / 2;
    let cy = (omin_y + omax_y) / 2;
    opening
        .iter()
        .map(|ring| {
            ring.iter()
                .map(|point| {
                    Point::new(
                        Nm::new(cx + (point.x.get() - cx) * 9 / 10),
                        Nm::new(cy + (point.y.get() - cy) * 9 / 10),
                    )
                })
                .collect()
        })
        .collect()
}

/// One pad in the preview: its source outline and its opening outline.
pub(super) type PreviewGroup = (Vec<Vec<Point>>, Vec<Vec<Point>>);

/// Draws the pad ghosts, the openings, the grid and the dimensions.
///
/// Each group is one pad: the source outline in violet dashes and the opening
/// filled amber. The first group carries the dimension lines, so a pair or a
/// quad stays readable without repeating the same label four times.
#[allow(clippy::too_many_arguments)]
pub(super) fn paint_preview(
    painter: &egui::Painter,
    rect: egui::Rect,
    theme: Theme,
    ppp: f32,
    caption: &str,
    groups: &[PreviewGroup],
    width_mm: f32,
    height_mm: Option<f32>,
    circle: bool,
) {
    painter.rect_filled(rect, 6.0, preview_fill(theme));
    let mut extent = Extent::default();
    for (source, opening) in groups {
        for ring in source.iter().chain(opening) {
            extent.add(ring);
        }
    }
    if groups.is_empty() {
        preview_grid(painter, theme, ppp, rect, rect.center());
        return;
    }
    let scale = ((rect.width() - 64.0 - 92.0).max(40.0) / extent.width().max(1_000_000.0))
        .min((rect.height() - 48.0 - 40.0).max(40.0) / extent.height().max(1_000_000.0));
    let centre = egui::pos2(
        rect.center().x - 14.0 - extent.centre().0 * scale,
        rect.center().y + extent.centre().1 * scale,
    );
    preview_grid(painter, theme, ppp, rect, centre);
    let to_screen = |point: &Point| {
        egui::pos2(
            centre.x + point.x.get() as f32 * scale,
            centre.y - point.y.get() as f32 * scale,
        )
    };
    for (source, _) in groups {
        for ring in source {
            let points = ring.iter().map(to_screen).collect::<Vec<_>>();
            for segment in dashed(&points, 6.0, 4.0) {
                painter.line_segment(segment, egui::Stroke::new(1.4, GHOST));
            }
        }
    }
    let fill = theme.accent_soft();
    let stroke = egui::Stroke::new(1.5, theme.accent());
    for (_, opening) in groups {
        for ring in opening {
            let points = ring.iter().map(to_screen).collect::<Vec<_>>();
            if points.len() >= 3 {
                painter.add(egui::Shape::convex_polygon(
                    points.clone(),
                    fill,
                    egui::Stroke::NONE,
                ));
                painter.add(egui::Shape::closed_line(points, stroke));
            }
        }
    }
    if let Some((_, opening)) = groups.first() {
        let drawn = opening
            .iter()
            .flat_map(|ring| ring.iter().map(to_screen))
            .collect::<Vec<_>>();
        if !drawn.is_empty() {
            let bounds = bounds_of(&drawn);
            let combined = groups
                .iter()
                .flat_map(|(_, opening)| opening.iter())
                .flat_map(|ring| ring.iter())
                .map(to_screen)
                .fold(bounds, |acc, point| {
                    acc.union(egui::Rect::from_min_max(point, point))
                });
            // The labels sit outside the whole group: above its top and to the
            // right of its right edge, while the lines keep the aperture's own
            // extent so a pair does not turn the size into a group size.
            let width_bounds = egui::Rect::from_min_max(
                egui::pos2(bounds.left(), combined.top()),
                egui::pos2(bounds.right(), bounds.bottom()),
            );
            dimension_width(painter, theme, rect, width_bounds, width_mm, circle);
            if let Some(height) = height_mm {
                let height_bounds = egui::Rect::from_min_max(
                    bounds.min,
                    egui::pos2(combined.right(), bounds.max.y),
                );
                dimension_height(painter, theme, rect, height_bounds, height);
            }
        }
    }
    painter.text(
        egui::pos2(rect.left() + 10.0, rect.top() + 12.0),
        egui::Align2::LEFT_CENTER,
        caption,
        egui::FontId::proportional(10.0),
        theme.text_tertiary(),
    );
}

#[cfg(test)]
mod tests {
    use super::opening_inset;

    #[test]
    fn an_opening_matching_the_pad_is_drawn_inset() {
        assert!((opening_inset(1_800_000, 1_800_000) - 0.9).abs() < f32::EPSILON);
        assert!((opening_inset(1_800_000, 1_760_000) - 0.9).abs() < f32::EPSILON);
    }

    #[test]
    fn a_compensated_opening_keeps_its_true_size() {
        assert!((opening_inset(1_800_000, 1_700_000) - 1.0).abs() < f32::EPSILON);
        assert!((opening_inset(0, 0) - 1.0).abs() < f32::EPSILON);
    }
}
