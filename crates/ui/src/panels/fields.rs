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
/// Height of a standard value slot inside a field surface.
pub(crate) const FIELD_VALUE_H: f32 = 24.0;
/// Outer height of a standard field surface, caption row included.
pub(crate) const FIELD_HEIGHT: f32 = FIELD_VALUE_H + 2.0 * INPUT_FIELD_PAD_Y;

/// Draws one editable value on a field surface.
///
/// `outlined` keeps a resting border for controls that need to read as an
/// input in a menu; a bare area uses only the field fill, with the accent edge
/// appearing on hover or keyboard focus. Labels stay outside the surface so
/// only the part that accepts input is marked.
fn field_surface(
    ui: &mut egui::Ui,
    theme: Theme,
    outlined: bool,
    add: impl FnOnce(&mut egui::Ui) -> egui::Response,
) -> egui::Response {
    let mut frame = egui::Frame::NONE
        .fill(theme.field())
        .corner_radius(egui::CornerRadius::same(4))
        .inner_margin(egui::Margin::symmetric(
            INPUT_FIELD_PAD_X as i8,
            INPUT_FIELD_PAD_Y as i8,
        ));
    if outlined {
        frame = frame.stroke(egui::Stroke::new(1.0, theme.panel_stroke()));
    }
    let shown = frame.show(ui, |ui| {
        // `DragValue` is a button at rest and paints its own fill and border
        // through `button_frame`. Suppress that inner frame so the surface
        // drawn here is the only box, not a box inside a box.
        ui.visuals_mut().button_frame = false;
        ui.visuals_mut().extreme_bg_color = egui::Color32::TRANSPARENT;
        add(ui)
    });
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

/// An editable value with a resting border.
pub(crate) fn field_box(
    ui: &mut egui::Ui,
    theme: Theme,
    add: impl FnOnce(&mut egui::Ui) -> egui::Response,
) -> egui::Response {
    field_surface(ui, theme, true, add)
}

/// An editable value shown by its field area alone; hover or focus adds the edge.
pub(crate) fn field_area(
    ui: &mut egui::Ui,
    theme: Theme,
    add: impl FnOnce(&mut egui::Ui) -> egui::Response,
) -> egui::Response {
    field_surface(ui, theme, false, add)
}
