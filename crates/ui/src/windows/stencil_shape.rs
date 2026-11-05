//! Shapes, presets and the preview for the stencil paste editor.

use super::stencil_aperture::PasteShape;
use super::stencil_widgets::{MONO_SIZE, preview_fill};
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
/// The mockup shows a grey rim around the amber opening even when the two
/// sizes are within two percent, so the drawing exaggerates that gap; the
/// numbers under the preview stay truthful.
pub(super) fn opening_inset(source_span: i64, open_span: i64) -> f32 {
    if source_span > 0 && open_span as f32 >= source_span as f32 * 0.97 {
        0.9
    } else {
        1.0
    }
}

/// Draws the opening over the source pad, both centred on their combined box.
///
/// The mockup shows a grey pad with an inset amber opening even when the two
/// sizes are almost equal, so a nearly identical opening is drawn five percent
/// smaller: the numbers underneath stay truthful.
pub(super) fn paint_preview(
    painter: &egui::Painter,
    rect: egui::Rect,
    theme: Theme,
    caption: &str,
    opening: &[Vec<Point>],
    source: &[Vec<Point>],
) {
    painter.rect(
        rect,
        6.0,
        preview_fill(theme),
        egui::Stroke::new(1.0, theme.panel_stroke()),
        egui::StrokeKind::Inside,
    );
    if opening.is_empty() {
        return;
    }
    let bounds = |rings: &[Vec<Point>]| {
        let mut min = [i64::MAX; 2];
        let mut max = [i64::MIN; 2];
        for ring in rings {
            for point in ring {
                min[0] = min[0].min(point.x.get());
                min[1] = min[1].min(point.y.get());
                max[0] = max[0].max(point.x.get());
                max[1] = max[1].max(point.y.get());
            }
        }
        (min, max)
    };
    let (source_min, source_max) = bounds(source);
    let (open_min, open_max) = bounds(opening);
    let source_span = if source.is_empty() {
        0
    } else {
        (source_max[0] - source_min[0]).max(source_max[1] - source_min[1])
    };
    let open_span = (open_max[0] - open_min[0])
        .max(open_max[1] - open_min[1])
        .max(1);
    let span = source_span.max(open_span).max(1) as f32;
    let scale = (rect.width().min(rect.height()) * 0.62) / span;
    let centre = rect.center();
    let inset = opening_inset(source_span, open_span);
    let to_points = |rings: &[Vec<Point>], shrink: f32, cx: i64, cy: i64| {
        rings
            .iter()
            .map(|ring| {
                ring.iter()
                    .map(|point| {
                        egui::pos2(
                            centre.x + (point.x.get() - cx) as f32 * scale * shrink,
                            centre.y - (point.y.get() - cy) as f32 * scale * shrink,
                        )
                    })
                    .collect::<Vec<_>>()
            })
            .collect::<Vec<_>>()
    };
    let source_cx = (source_min[0] + source_max[0]) / 2;
    let source_cy = (source_min[1] + source_max[1]) / 2;
    let open_cx = (open_min[0] + open_max[0]) / 2;
    let open_cy = (open_min[1] + open_max[1]) / 2;
    let pad_fill = match theme {
        Theme::Light => egui::Color32::from_rgb(0xd9, 0xdf, 0xde),
        Theme::Dark | Theme::Midnight => egui::Color32::from_rgb(0x20, 0x28, 0x33),
    };
    for ring in to_points(source, 1.0, source_cx, source_cy) {
        if ring.len() > 2 {
            painter.add(egui::Shape::convex_polygon(
                ring,
                pad_fill,
                egui::Stroke::new(1.4, theme.text_tertiary()),
            ));
        }
    }
    for ring in to_points(opening, inset, open_cx, open_cy) {
        if ring.len() > 1 {
            painter.add(egui::Shape::closed_line(
                ring,
                egui::Stroke::new(2.0, theme.accent()),
            ));
        }
    }
    painter.circle_filled(centre, 2.0, theme.text_tertiary());
    painter.text(
        rect.left_bottom() + egui::vec2(8.0, -6.0),
        egui::Align2::LEFT_BOTTOM,
        caption,
        egui::FontId::proportional(MONO_SIZE - 3.0),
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
