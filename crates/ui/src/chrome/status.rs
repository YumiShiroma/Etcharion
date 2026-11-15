//! The pointer and snap readout in the status bar.

use crate::object_info::{layer_kind_name, object_kind_name};
use crate::*;
use etcharion_render::SnapKind;

/// One axis of the readout: the letter and its editable figure.
fn axis_readout(ui: &mut egui::Ui, letter: &str, value: &mut f32, theme: Theme) -> bool {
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
        ui.add_sized(
            [82.0, 20.0],
            egui::DragValue::new(value)
                .speed(0.01)
                .max_decimals(4)
                .custom_formatter(|number, _| format!("{number:.4}")),
        )
        .changed()
    })
    .inner
}

impl Shell {
    /// Pointer readout: the two coordinates and the unit they are read in.
    ///
    /// The numbers sit in their own field, larger than anything else in the
    /// card: a pad, a drill or a placement is checked against them, so they are
    /// what the eye should land on first. The grid step lives in the Snap row:
    /// printing it here as well made the same number appear twice in one card.
    pub(crate) fn cursor_status(&mut self, ui: &mut egui::Ui) {
        let scale = if self.units_mil { 1.0 / 25.4 } else { 1.0 };
        let unit = if self.units_mil { "mil" } else { "mm" };
        let space = self.board.origins.space();
        let space = [space.x.get() as f32 / 1e6, space.y.get() as f32 / 1e6];
        let cursor_relative = self.cursor.world.map(|[x, y]| [x - space[0], y - space[1]]);

        let shown = cursor_relative.map(|[x, y]| [x * scale, y * scale]);
        // A field nobody is typing in follows the pointer; the entry is a way to
        // go somewhere, not a second copy of the last trip.
        if let Some([x, y]) = shown {
            self.cursor.goto_x = x;
            self.cursor.goto_y = y;
        }
        let mut changed = false;
        let theme = self.theme;
        egui::Frame::NONE
            .fill(theme.field())
            .stroke(egui::Stroke::new(1.0, theme.panel_stroke()))
            .corner_radius(egui::CornerRadius::same(4))
            .inner_margin(egui::Margin::symmetric(8, 4))
            .show(ui, |ui| {
                // The field is as wide as the pair it holds, not as wide as the
                // card: the unit then sits beside the figures instead of at the
                // far edge of a half-empty box.
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    changed |= axis_readout(ui, "X", &mut self.cursor.goto_x, theme);
                    ui.add_space(10.0);
                    changed |= axis_readout(ui, "Y", &mut self.cursor.goto_y, theme);
                    ui.add_space(2.0);
                    ui.label(
                        egui::RichText::new(unit)
                            .size(10.0)
                            .color(theme.text_tertiary()),
                    );
                });
            })
            .response
            .on_hover_text(self.localizer.tr("panel-goto-hint"));
        if changed {
            let world = [
                self.cursor.goto_x / scale + space[0],
                self.cursor.goto_y / scale + space[1],
            ];
            self.goto(world, ui.ctx());
        }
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
