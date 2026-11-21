//! The pointer and snap readout in the status bar.

use crate::object_info::{layer_kind_name, object_kind_name};
use crate::*;
use etcharion_render::SnapKind;

/// One axis of the readout: the letter and its editable figure.
///
/// `slot` is the width the card can give the figure; the field shrinks with it
/// rather than running over the next axis, and clips a figure that still does
/// not fit. Returns whether the field changed and whether it holds the
/// keyboard, so the caller can keep the readout out of a field being typed in.
fn axis_readout(
    ui: &mut egui::Ui,
    letter: &str,
    value: &mut f32,
    theme: Theme,
    slot: f32,
) -> (bool, bool) {
    ui.label(
        egui::RichText::new(letter)
            .size(10.0)
            .strong()
            .color(theme.text_secondary()),
    );
    ui.scope(|ui| {
        ui.style_mut().drag_value_text_style = egui::TextStyle::Monospace;
        ui.style_mut()
            .text_styles
            .insert(egui::TextStyle::Monospace, egui::FontId::monospace(15.0));
        // A fixed slot: the figure changes width as the pointer crosses a
        // 9.9999/10.0000 boundary, and a box that hugs its content would
        // breathe with it while the pointer moves.
        let response = ui.add_sized(
            [slot, 20.0],
            egui::DragValue::new(value)
                .speed(0.01)
                .max_decimals(4)
                .custom_formatter(|number, _| format!("{number:.4}")),
        );
        (response.changed(), response.has_focus())
    })
    .inner
}

impl Shell {
    /// Pointer readout: the two coordinates.
    ///
    /// The numbers sit in their own field, larger than anything else in the
    /// card: a pad, a drill or a placement is checked against them, so they are
    /// what the eye should land on first. The unit is chosen on the card's
    /// header, and the grid step is the field beside this one.
    pub(crate) fn cursor_status(&mut self, ui: &mut egui::Ui) {
        let scale = crate::unit_scale(self.units_mil) as f32;
        let space = self.board.origins.space();
        let space = [space.x.to_mm() as f32, space.y.to_mm() as f32];
        let cursor_relative = self
            .cursor
            .world
            .map(|world| crate::oriented::relative(world, space));

        let shown = cursor_relative.map(|[x, y]| [x * scale, y * scale]);
        // A field nobody is typing in follows the pointer; the entry is a way to
        // go somewhere, not a second copy of the last trip. A field with the
        // keyboard keeps what was typed: overwriting it would make leaving the
        // field re-apply a stale figure, and that re-apply would read as a
        // command and ask for a warp the owner never made.
        if !self.cursor.goto_editing
            && let Some([x, y]) = shown
        {
            self.cursor.goto_x = x;
            self.cursor.goto_y = y;
        }
        let mut changed = false;
        let mut focused = false;
        let theme = self.theme;
        // The card's tooltip does not depend on the two fields, so it is built
        // once for the card instead of again inside the row that draws it.
        let goto_hint = self.localizer.tr("panel-goto-hint");
        // Two figures and their letters share the card; a narrowed stack
        // squeezes the slots instead of the boxed figures running together.
        let slot = crate::panels::axis_slot(ui.available_width());
        egui::Frame::NONE
            .fill(theme.field())
            .stroke(egui::Stroke::new(1.0, theme.panel_stroke()))
            .corner_radius(egui::CornerRadius::same(4))
            .inner_margin(egui::Margin::symmetric(8, 4))
            .show(ui, |ui| {
                // The field is as wide as the pair it holds, not as wide as the
                // card: the step and the units sit beside it, so the box does
                // not stretch into empty space.
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    let (x_changed, x_focused) =
                        axis_readout(ui, "X", &mut self.cursor.goto_x, theme, slot);
                    changed |= x_changed;
                    focused |= x_focused;
                    ui.add_space(10.0);
                    let (y_changed, y_focused) =
                        axis_readout(ui, "Y", &mut self.cursor.goto_y, theme, slot);
                    changed |= y_changed;
                    focused |= y_focused;
                });
            })
            .response
            .on_hover_text(goto_hint);
        // Only an edit moves the pointer: the readout following the cursor is
        // written before the field is drawn, so a figure nobody touched cannot
        // report a change of its own.
        if changed {
            // A coordinate typed or dragged here is the command the warp exists
            // for; arming it explicitly keeps a keyboard edit working without
            // letting a startup click arm anything.
            self.cursor.warp_armed = true;
            let world = [
                self.cursor.goto_x / scale + space[0],
                self.cursor.goto_y / scale + space[1],
            ];
            self.goto(world, ui.ctx());
        }
        self.cursor.goto_editing = focused;
    }

    /// What sits under the pointer: the snap target and the stack position.
    ///
    /// This lives in the status line, not under the coordinates: it answers the
    /// same question the status line does — what the next click will act on.
    pub(crate) fn hover_hint(&self, ui: &mut egui::Ui) {
        if let Some(snap) = self.cursor.snap
            && let Some(layer) = self.board.layers.get(snap.hit.layer)
            && let Some(object) = layer.objects.get(snap.hit.object)
        {
            let kind = match snap.kind {
                SnapKind::Vertex => self.localizer.tr("snap-vertex"),
                SnapKind::Edge => self.localizer.tr("snap-edge"),
            };
            let name = if object.aperture == 0 {
                kind
            } else {
                format!("D{} · {kind}", object.aperture)
            };
            ui.add_space(6.0);
            ui.label(
                egui::RichText::new(name)
                    .size(12.0)
                    .color(self.theme.accent()),
            )
            .on_hover_text(format!(
                "{} · {} · {}",
                layer.name,
                layer_kind_name(&self.localizer, layer.kind()),
                object_kind_name(&self.localizer, object.kind)
            ));
        }
        if let Some((position, total)) = self.pick_cycle.position()
            && self
                .cursor
                .raw
                .is_some_and(|raw| self.pick_cycle.is_same(raw, *self.camera))
        {
            ui.add_space(6.0);
            ui.label(
                egui::RichText::new(format!("{position}/{total}"))
                    .size(12.0)
                    .monospace()
                    .color(self.theme.text_secondary()),
            );
        }
    }
}
