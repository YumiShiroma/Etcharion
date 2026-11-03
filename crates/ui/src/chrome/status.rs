//! The pointer and snap readout in the status bar.

use crate::object_info::{layer_kind_name, object_kind_name};
use crate::*;
use etcharion_render::SnapKind;

impl Shell {
    /// Pointer readout: the two coordinates and the unit they are read in.
    ///
    /// The grid step lives in the Snap row of the panel: printing it here as
    /// well made the same number appear twice in one card.
    pub(crate) fn cursor_status(&mut self, ui: &mut egui::Ui) {
        let scale = if self.units_mil { 1.0 / 25.4 } else { 1.0 };
        let unit = if self.units_mil { "mil" } else { "mm" };
        let space = self.board.origins.space();
        let space = [space.x.get() as f32 / 1e6, space.y.get() as f32 / 1e6];
        let cursor_relative = self.cursor.world.map(|[x, y]| [x - space[0], y - space[1]]);

        match cursor_relative {
            Some([x, y]) => {
                let value = |ui: &mut egui::Ui, number: f32| {
                    ui.label(
                        egui::RichText::new(format!("{number:.4}"))
                            .size(13.0)
                            .monospace()
                            .color(self.theme.text()),
                    );
                };
                ui.horizontal(|ui| {
                    self.coords_text(ui, "X");
                    value(ui, x * scale);
                    ui.add_space(12.0);
                    self.coords_text(ui, "Y");
                    value(ui, y * scale);
                    ui.add_space(6.0);
                    ui.label(
                        egui::RichText::new(unit)
                            .size(9.5)
                            .color(self.theme.text_tertiary()),
                    );
                });
            }
            None => {
                ui.label(
                    egui::RichText::new("X —   Y —")
                        .size(12.0)
                        .monospace()
                        .color(self.theme.text_tertiary()),
                );
            }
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
