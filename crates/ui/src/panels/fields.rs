//! Shared input-field surface for editable values.
//!
//! A bare `DragValue` reads as static text because it draws only its number
//! until hovered. The box below marks just the value that accepts input, not
//! the labels or the whole row around it.

use crate::*;

/// Horizontal padding inside one editable input field's box.
pub(crate) const INPUT_FIELD_PAD_X: f32 = 6.0;
/// Vertical padding inside one editable input field's box.
pub(crate) const INPUT_FIELD_PAD_Y: f32 = 2.0;

/// Draws one editable value on its own field surface.
///
/// Labels and surrounding rows stay outside the box, so the border marks only
/// the part that accepts input instead of an entire card or block. Hover and
/// keyboard focus brighten the edge with the accent line.
pub(crate) fn field_box(
    ui: &mut egui::Ui,
    theme: Theme,
    add: impl FnOnce(&mut egui::Ui) -> egui::Response,
) -> egui::Response {
    let shown = egui::Frame::NONE
        .fill(theme.field())
        .stroke(egui::Stroke::new(1.0, theme.panel_stroke()))
        .corner_radius(egui::CornerRadius::same(4))
        .inner_margin(egui::Margin::symmetric(
            INPUT_FIELD_PAD_X as i8,
            INPUT_FIELD_PAD_Y as i8,
        ))
        .show(ui, add);
    let response = shown.inner;
    if response.has_focus() || ui.rect_contains_pointer(shown.response.rect) {
        ui.painter().rect_stroke(
            shown.response.rect,
            egui::CornerRadius::same(4),
            egui::Stroke::new(1.0, theme.accent_line()),
            egui::StrokeKind::Inside,
        );
    }
    response
}
