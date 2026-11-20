//! Shapes, presets and the preview for the stencil paste editor.

use super::aperture_preview::{
    Extent, bounds_of, dashed, dimension_height, dimension_width, preview_grid,
};
use super::aperture_state::GHOST;
use super::stencil_paste::PasteShape;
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
    let nm = |value: f64| Nm::from_mm(value);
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
                corner_radius: Nm::ZERO,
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
                corner: Nm::ZERO,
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

/// One pad in the preview: its source outline and its opening outline.
pub(super) type PreviewGroup = (Vec<Vec<Point>>, Vec<Vec<Point>>);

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

/// Keeps the opening exactly at its computed size.
///
/// The mockup exaggerated a small rim around the opening; the editor should
/// show the pad and the opening at their real sizes instead.
pub(super) fn inset_opening(opening: &[Vec<Point>], _source: &[Vec<Point>]) -> Vec<Vec<Point>> {
    opening.to_vec()
}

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
    let scale = ((rect.width() - 150.0).max(40.0) / extent.width().max(1_000_000.0))
        .min((rect.height() - 112.0).max(40.0) / extent.height().max(1_000_000.0));
    let centre = egui::pos2(
        rect.center().x - extent.centre().0 * scale,
        rect.center().y + extent.centre().1 * scale,
    );
    preview_grid(painter, theme, ppp, rect, centre);
    let to_screen = |point: &Point| {
        egui::pos2(
            centre.x + point.x.get() as f32 * scale,
            centre.y - point.y.get() as f32 * scale,
        )
    };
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
    for (source, _) in groups {
        for ring in source {
            let points = ring.iter().map(to_screen).collect::<Vec<_>>();
            for segment in dashed(&points, 6.0, 4.0) {
                painter.line_segment(segment, egui::Stroke::new(1.4, GHOST));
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
            dimension_width(
                painter,
                theme,
                rect,
                width_bounds,
                width_mm,
                circle,
                egui::Color32::TRANSPARENT,
            );
            if let Some(height) = height_mm {
                let height_bounds = egui::Rect::from_min_max(
                    bounds.min,
                    egui::pos2(combined.right(), bounds.max.y),
                );
                dimension_height(
                    painter,
                    theme,
                    rect,
                    height_bounds,
                    height,
                    egui::Color32::TRANSPARENT,
                );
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
