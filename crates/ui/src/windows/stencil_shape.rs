//! Helpers for the stencil paste editor: shapes, presets and dims.

use super::stencil_aperture::PasteShape;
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

/// A millimetre row used by the paste editor.
pub(super) fn mm_row(
    ui: &mut egui::Ui,
    localizer: &Localizer,
    theme: Theme,
    key: &str,
    value: &mut f32,
) {
    control_row(ui, theme, &localizer.tr(key), |ui| {
        ui.add(
            egui::DragValue::new(value)
                .speed(0.01)
                .range(0.0..=20.0)
                .max_decimals(3)
                .suffix(" mm"),
        );
    });
}

/// Draws the opening over the source pad, both centred on their combined box.
pub(super) fn paint_preview(
    painter: &egui::Painter,
    rect: egui::Rect,
    theme: Theme,
    localizer: &Localizer,
    opening: &[Vec<Point>],
    source: &[Vec<Point>],
) {
    painter.rect_filled(rect, 2.0, theme.field());
    painter.rect_stroke(
        rect,
        egui::CornerRadius::same(2),
        egui::Stroke::new(1.0, theme.panel_stroke()),
        egui::StrokeKind::Inside,
    );
    if opening.is_empty() {
        return;
    }
    let mut min = [i64::MAX; 2];
    let mut max = [i64::MIN; 2];
    for ring in opening.iter().chain(source) {
        for point in ring {
            min[0] = min[0].min(point.x.get());
            min[1] = min[1].min(point.y.get());
            max[0] = max[0].max(point.x.get());
            max[1] = max[1].max(point.y.get());
        }
    }
    let span = ((max[0] - min[0]).max(max[1] - min[1]).max(1)) as f32;
    let scale = (rect.width().min(rect.height()) * 0.76) / span;
    let centre = rect.center();
    let cx = (min[0] + max[0]) / 2;
    let cy = (min[1] + max[1]) / 2;
    let draw = |rings: &[Vec<Point>], stroke: egui::Stroke| {
        for ring in rings {
            let points = ring
                .iter()
                .map(|point| {
                    egui::pos2(
                        centre.x + (point.x.get() - cx) as f32 * scale,
                        centre.y - (point.y.get() - cy) as f32 * scale,
                    )
                })
                .collect::<Vec<_>>();
            if points.len() > 1 {
                painter.add(egui::Shape::line(points, stroke));
            }
        }
    };
    draw(source, egui::Stroke::new(1.0, theme.text_tertiary()));
    draw(opening, egui::Stroke::new(1.4, theme.accent_strong()));
    painter.text(
        rect.left_bottom() + egui::vec2(6.0, -6.0),
        egui::Align2::LEFT_BOTTOM,
        localizer.tr("stencil-paste-preview"),
        egui::FontId::proportional(9.0),
        theme.text_tertiary(),
    );
}

/// An uppercase section heading in the editor.
pub(super) fn section(ui: &mut egui::Ui, theme: Theme, text: &str) {
    ui.label(
        egui::RichText::new(text.to_uppercase())
            .size(9.0)
            .color(theme.text_tertiary()),
    );
}

/// A bordered card with a heading, the editor's unit of grouping.
pub(super) fn card(ui: &mut egui::Ui, theme: Theme, title: &str, add: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::NONE
        .fill(theme.field())
        .stroke(egui::Stroke::new(1.0, theme.panel_stroke()))
        .corner_radius(egui::CornerRadius::same(6))
        .inner_margin(egui::Margin::symmetric(12, 10))
        .show(ui, |ui| {
            section(ui, theme, title);
            ui.add_space(3.0);
            add(ui);
        });
}

/// A right-aligned read-only value with the mockup's field look.
pub(super) fn value_box(ui: &mut egui::Ui, theme: Theme, text: &str) {
    egui::Frame::NONE
        .fill(theme.background())
        .stroke(egui::Stroke::new(1.0, theme.panel_stroke()))
        .corner_radius(egui::CornerRadius::same(4))
        .inner_margin(egui::Margin::symmetric(6, 3))
        .show(ui, |ui| {
            ui.label(
                egui::RichText::new(text)
                    .size(11.0)
                    .monospace()
                    .color(theme.text()),
            );
        });
}

/// A label on the left and a control on the right.
pub(super) fn control_row(
    ui: &mut egui::Ui,
    theme: Theme,
    label: &str,
    add: impl FnOnce(&mut egui::Ui),
) {
    ui.horizontal(|ui| {
        ui.label(
            egui::RichText::new(label)
                .size(10.5)
                .color(theme.text_secondary()),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), add);
    });
    ui.separator();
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

/// A label on the left and a read-only value on the right.
pub(super) fn value_row(ui: &mut egui::Ui, theme: Theme, label: &str, value: &str) {
    ui.horizontal(|ui| {
        ui.label(
            egui::RichText::new(label)
                .size(10.5)
                .color(theme.text_secondary()),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            value_box(ui, theme, value);
        });
    });
    ui.separator();
}
