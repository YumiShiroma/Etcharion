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
        // through `button_frame`; while editing it switches to a `TextEdit`
        // whose focused frame strokes with `selection.stroke` and fills with
        // the text-edit background. Suppress both inner frames so the surface
        // drawn here is the only box, not a box inside a box. The selection
        // stroke keeps its colour (selected text uses it) but loses its width.
        ui.visuals_mut().button_frame = false;
        ui.visuals_mut().extreme_bg_color = egui::Color32::TRANSPARENT;
        ui.visuals_mut().text_edit_bg_color = Some(egui::Color32::TRANSPARENT);
        let mut selection = ui.visuals().selection;
        selection.stroke.width = 0.0;
        ui.visuals_mut().selection = selection;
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

#[cfg(test)]
mod tests {
    use super::*;
    use egui_kittest::Harness;
    use egui_kittest::kittest::Queryable;

    struct Probe {
        value: f64,
    }

    fn render(ui: &mut egui::Ui, probe: &mut Probe) {
        Theme::Dark.apply(ui.ctx());
        crate::panels::field_area(ui, Theme::Dark, |ui| {
            ui.add(egui::DragValue::new(&mut probe.value).speed(0.1))
        });
    }

    fn stroked_rects(shapes: &[egui::epaint::ClippedShape]) -> Vec<egui::Rect> {
        fn walk(shape: &egui::Shape, out: &mut Vec<egui::Rect>) {
            match shape {
                egui::Shape::Rect(rect) if rect.stroke.width > 0.0 => out.push(rect.rect),
                egui::Shape::Vec(shapes) => {
                    for shape in shapes {
                        walk(shape, out);
                    }
                }
                _ => {}
            }
        }
        let mut out = Vec::new();
        for clipped in shapes {
            walk(&clipped.shape, &mut out);
        }
        out
    }

    #[test]
    fn an_editing_drag_value_keeps_only_the_outer_field_edge() {
        let mut harness = Harness::builder()
            .with_size([180.0, 60.0])
            .build_ui_state(render, Probe { value: 1.25 });
        harness.run();
        harness
            .get_by_role(egui::accesskit::Role::SpinButton)
            .click();
        harness.run();
        let strokes = stroked_rects(&harness.output().shapes);
        assert_eq!(
            strokes.len(),
            1,
            "a focused DragValue painted an inner frame: {strokes:?}"
        );
    }
}
