//! The pointer and snap readout in the status bar.

use crate::object_info::{layer_kind_name, object_kind_name};
use crate::*;
use etcharion_render::SnapKind;

impl Shell {
    /// Pointer readout: position, unit and the object the cursor is snapped to.
    pub(crate) fn cursor_status(&mut self, ui: &mut egui::Ui) {
        let scale = if self.units_mil { 1.0 / 25.4 } else { 1.0 };
        let unit = if self.units_mil { "mil" } else { "mm" };
        let space = self.board.origins.space();
        let space = [space.x.get() as f32 / 1e6, space.y.get() as f32 / 1e6];
        let cursor_relative = self.cursor.world.map(|[x, y]| [x - space[0], y - space[1]]);

        match cursor_relative {
            Some([x, y]) => {
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new("X")
                            .size(9.5)
                            .color(self.theme.text_tertiary()),
                    );
                    ui.label(
                        egui::RichText::new(format!("{:.4}", x * scale))
                            .size(13.0)
                            .monospace()
                            .color(self.theme.text()),
                    );
                    ui.add_space(8.0);
                    ui.label(
                        egui::RichText::new("Y")
                            .size(9.5)
                            .color(self.theme.text_tertiary()),
                    );
                    ui.label(
                        egui::RichText::new(format!("{:.4}", y * scale))
                            .size(13.0)
                            .monospace()
                            .color(self.theme.text()),
                    );
                    ui.label(
                        egui::RichText::new(unit)
                            .size(9.0)
                            .color(self.theme.text_tertiary()),
                    );
                    // The grid step belongs next to the coordinates: it is the
                    // unit the same numbers are snapped to.
                    ui.add_space(10.0);
                    ui.label(
                        egui::RichText::new(self.localizer.tr("panel-grid-step"))
                            .size(9.0)
                            .color(self.theme.text_tertiary()),
                    );
                    ui.add(
                        egui::DragValue::new(&mut self.snap_step_mm)
                            .speed(0.001)
                            .range(0.000_1..=99_999.999_9)
                            .max_decimals(4)
                            .suffix(" mm"),
                    )
                    .on_hover_text(self.localizer.tr("panel-grid-scale-hint"));
                });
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
                            .size(9.5)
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
                            .size(9.5)
                            .monospace()
                            .color(self.theme.text_secondary()),
                    );
                }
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
}
